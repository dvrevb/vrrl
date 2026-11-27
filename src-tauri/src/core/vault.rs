//! The password vault: `vault.bin`, next to config.json.
//!
//! The file is one sealed box. A header in the clear says how to derive the
//! key, then AES-256-GCM seals the passwords with a key Argon2id derives
//! from the master password. The header is authenticated too, so changing
//! any byte of the file makes it unreadable rather than different.
//!
//! | bytes | what |
//! |---|---|
//! | 8 | magic `vrrlvalt` |
//! | 2 | layout version (1), little-endian |
//! | 12 | Argon2id memory (KiB), passes, lanes: three little-endian u32 |
//! | 16 | salt |
//! | 12 | nonce, fresh for every save |
//! | rest | the passwords as JSON padded with spaces, encrypted, then the 16-byte tag |
//!
//! The padding brings the JSON up to a power of two, at least 1 KiB, so the
//! file's size never tells how long a password is. JSON allows trailing
//! spaces, so files saved before padding open the same way.
//!
//! While the vault is unlocked, only the key (on the heap, see `Key`) and
//! the sealed bytes stay in memory. A password is decrypted when it's
//! needed and wiped once used.
//! Items in config.json point at their password by `secretRef`; the vault
//! maps those refs to passwords and holds nothing else.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::platform::Storage;

pub const FILE_NAME: &str = "vault.bin";

const MAGIC: &[u8; 8] = b"vrrlvalt";
const LAYOUT: u16 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
const TAG_LEN: usize = 16;
const HEADER_LEN: usize = MAGIC.len() + 2 + 12 + SALT_LEN + NONCE_LEN;
/// The least the JSON is padded to: one password of any likely length, or
/// about twenty ordinary ones, fit without changing the file's size.
const MIN_PADDED: usize = 1024;

/// How hard the master password is to guess: Argon2id's cost settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kdf {
    pub memory_kib: u32,
    pub passes: u32,
    pub lanes: u32,
}

/// What new vaults use: 64 MiB and three passes, a few hundred
/// milliseconds per unlock on a current computer.
pub const DEFAULT_KDF: Kdf = Kdf {
    memory_kib: 64 * 1024,
    passes: 3,
    lanes: 1,
};

/// The most a vault file may ask for. A damaged or hostile file mustn't
/// make unlocking take gigabytes or minutes.
const MAX_KDF: Kdf = Kdf {
    memory_kib: 1024 * 1024,
    passes: 64,
    lanes: 16,
};

// vrrl must be able to open the vaults it writes.
const _: () = assert!(
    DEFAULT_KDF.memory_kib <= MAX_KDF.memory_kib
        && DEFAULT_KDF.passes <= MAX_KDF.passes
        && DEFAULT_KDF.lanes <= MAX_KDF.lanes
);

/// On the heap, filled in place: moving a key moves only the pointer, so
/// no stale copy of its bytes is left behind wherever it was before.
type Key = Box<Zeroizing<[u8; KEY_LEN]>>;

const _: () = assert!(std::mem::size_of::<Key>() == std::mem::size_of::<usize>());

/// Why a vault operation didn't happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultError {
    /// There's no vault file yet.
    Missing,
    Locked,
    WrongPassword,
    /// The vault holds no password under this ref.
    NotStored,
    /// A vault already exists, so a new one would replace it.
    Exists,
    /// The vault file can't be used: not a vault, damaged, or newer.
    Unreadable(String),
    /// Something else went wrong, such as writing the file.
    Failed(String),
}

impl VaultError {
    /// The error's name for the frontend (`VaultError` in `src/shared/types.ts`).
    fn kind(&self) -> &'static str {
        match self {
            VaultError::Missing => "missing",
            VaultError::Locked => "locked",
            VaultError::WrongPassword => "wrongPassword",
            VaultError::NotStored => "notStored",
            VaultError::Exists => "exists",
            VaultError::Unreadable(_) => "unreadable",
            VaultError::Failed(_) => "failed",
        }
    }
}

impl fmt::Display for VaultError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VaultError::Missing => write!(f, "There's no vault yet. Set it up in Settings."),
            VaultError::Locked => write!(f, "The vault is locked."),
            VaultError::WrongPassword => write!(f, "Wrong master password. Try again."),
            VaultError::NotStored => write!(f, "No password is stored for it. Enter one in Settings."),
            VaultError::Exists => write!(f, "A vault already exists."),
            VaultError::Unreadable(reason) => write!(f, "vrrl can't read its vault file: {reason}."),
            VaultError::Failed(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for VaultError {}

/// `{ kind, message }`, so the frontend can both branch and show it.
impl Serialize for VaultError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut error = serializer.serialize_struct("VaultError", 2)?;
        error.serialize_field("kind", self.kind())?;
        error.serialize_field("message", &self.to_string())?;
        error.end()
    }
}

/// What the vault decrypts to.
#[derive(Default, Serialize, Deserialize)]
struct Contents {
    secrets: BTreeMap<String, Zeroizing<String>>,
}

/// A vault file split into its parts.
struct Sealed<'a> {
    header: &'a [u8],
    kdf: Kdf,
    salt: &'a [u8],
    nonce: &'a [u8],
    ciphertext: &'a [u8],
}

impl<'a> Sealed<'a> {
    fn parse(bytes: &'a [u8]) -> Result<Self, VaultError> {
        let unreadable = |reason: &str| VaultError::Unreadable(reason.to_owned());
        if !bytes.starts_with(MAGIC) {
            return Err(unreadable("it isn't a vrrl vault"));
        }
        if bytes.len() < HEADER_LEN + TAG_LEN {
            return Err(unreadable("it's cut short"));
        }
        let u16_at = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
        let u32_at = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        match u16_at(8) {
            LAYOUT => {}
            v if v > LAYOUT => return Err(unreadable("it was written by a newer version of vrrl")),
            _ => return Err(unreadable("its layout isn't one vrrl knows")),
        }
        let kdf = Kdf {
            memory_kib: u32_at(10),
            passes: u32_at(14),
            lanes: u32_at(18),
        };
        let in_range = |value: u32, max: u32| (1..=max).contains(&value);
        if !in_range(kdf.memory_kib, MAX_KDF.memory_kib)
            || !in_range(kdf.passes, MAX_KDF.passes)
            || !in_range(kdf.lanes, MAX_KDF.lanes)
        {
            return Err(unreadable("its key settings are out of range"));
        }
        let salt_at = 22;
        let nonce_at = salt_at + SALT_LEN;
        Ok(Sealed {
            header: &bytes[..HEADER_LEN],
            kdf,
            salt: &bytes[salt_at..nonce_at],
            nonce: &bytes[nonce_at..HEADER_LEN],
            ciphertext: &bytes[HEADER_LEN..],
        })
    }

    fn open(&self, key: &Key) -> Result<Contents, VaultError> {
        let plain = Zeroizing::new(
            cipher(key)
                .decrypt(
                    &nonce(self.nonce),
                    Payload {
                        msg: self.ciphertext,
                        aad: self.header,
                    },
                )
                // A wrong key and a changed file look the same to GCM.
                .map_err(|_| VaultError::WrongPassword)?,
        );
        serde_json::from_slice(&plain).map_err(|_| VaultError::Unreadable("its contents are damaged".to_owned()))
    }
}

/// Seal `contents` into a vault file's bytes, with a fresh nonce.
fn seal(key: &Key, kdf: Kdf, salt: &[u8], contents: &Contents) -> Result<Vec<u8>, VaultError> {
    seal_plain(key, kdf, salt, &padded(contents))
}

/// `contents` as JSON, followed by spaces up to the next power of two (at
/// least `MIN_PADDED` bytes).
fn padded(contents: &Contents) -> Zeroizing<Vec<u8>> {
    let mut count = Count(0);
    serde_json::to_writer(&mut count, contents).expect("passwords serialize to JSON");
    let len = count.0.max(MIN_PADDED).next_power_of_two();
    // Sized once up front: a buffer that grew would leave copies of the
    // passwords behind in freed memory.
    let mut plain = Zeroizing::new(Vec::with_capacity(len));
    serde_json::to_writer(&mut *plain, contents).expect("passwords serialize to JSON");
    plain.resize(len, b' ');
    plain
}

/// Counts the bytes written to it, to size a buffer before filling it.
struct Count(usize);

impl std::io::Write for Count {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 += bytes.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Seal `plain` into a vault file's bytes, with a fresh nonce.
fn seal_plain(key: &Key, kdf: Kdf, salt: &[u8], plain: &[u8]) -> Result<Vec<u8>, VaultError> {
    let nonce_bytes: [u8; NONCE_LEN] = random()?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + plain.len() + TAG_LEN);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&LAYOUT.to_le_bytes());
    for value in [kdf.memory_kib, kdf.passes, kdf.lanes] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(salt);
    bytes.extend_from_slice(&nonce_bytes);
    let sealed = cipher(key)
        .encrypt(
            &nonce(&nonce_bytes),
            Payload {
                msg: plain,
                aad: &bytes,
            },
        )
        .map_err(|_| VaultError::Failed("vrrl couldn't encrypt the vault.".to_owned()))?;
    bytes.extend_from_slice(&sealed);
    Ok(bytes)
}

fn cipher(key: &Key) -> Aes256Gcm {
    Aes256Gcm::new_from_slice(key.as_slice()).expect("the key is 32 bytes")
}

fn nonce(bytes: &[u8]) -> Nonce<aes_gcm::aead::consts::U12> {
    Nonce::try_from(bytes).expect("the nonce is 12 bytes")
}

fn derive_key(password: &str, salt: &[u8], kdf: Kdf) -> Result<Key, VaultError> {
    let failed = |e: argon2::Error| VaultError::Failed(format!("vrrl couldn't derive the vault's key ({e})."));
    let params = argon2::Params::new(kdf.memory_kib, kdf.passes, kdf.lanes, Some(KEY_LEN)).map_err(failed)?;
    let argon = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut key: Key = Box::new(Zeroizing::new([0u8; KEY_LEN]));
    argon
        .hash_password_into(password.as_bytes(), salt, key.as_mut_slice())
        .map_err(failed)?;
    Ok(key)
}

fn random<const N: usize>() -> Result<[u8; N], VaultError> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes)
        .map_err(|e| VaultError::Failed(format!("The system gave vrrl no random numbers ({e}).")))?;
    Ok(bytes)
}

/// Where the vault stands, for Settings and the wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    Missing,
    Locked,
    Unlocked,
    /// The file is there but can't be used.
    Unreadable,
}

/// Sent to the frontend. Mirrors `VaultStatus` in `src/shared/types.ts`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub state: State,
    /// The refs that have a password, while unlocked. Refs aren't secret:
    /// config.json holds them too.
    pub stored: Vec<String>,
    /// Why the file can't be used, when it can't.
    pub problem: Option<String>,
    /// Where vault.bin lives.
    pub path: String,
}

/// What `lock_if_idle` found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idle {
    /// It had gone unused for the whole timeout, and is locked now.
    LockedNow,
    /// Still in use: check again after this long.
    Remaining(Duration),
    /// Locked already, or unlocked again since: this check is over.
    Over,
}

enum Inner {
    Missing,
    Locked,
    Unreadable(String),
    Unlocked(Open),
}

struct Open {
    key: Key,
    /// The file's bytes as last read or written.
    sealed: Vec<u8>,
    stored: BTreeSet<String>,
    last_used: Instant,
    /// Tells this unlock from later ones, for idle checks.
    session: u64,
}

/// The vault file and whether it's unlocked. Each method takes the storage
/// and the time, so tests can fake both.
pub struct Vault {
    path: PathBuf,
    kdf: Kdf,
    inner: Mutex<Inner>,
    sessions: Mutex<u64>,
}

impl Vault {
    /// See what's at `path`: no vault, a locked one, or one that can't be used.
    pub fn load(storage: &dyn Storage, path: PathBuf, kdf: Kdf) -> Self {
        let inner = match storage.read_bytes(&path) {
            Ok(None) => Inner::Missing,
            Ok(Some(bytes)) => match Sealed::parse(&bytes) {
                Ok(_) => Inner::Locked,
                Err(e) => Inner::Unreadable(reason(e)),
            },
            Err(e) => Inner::Unreadable(format!("it couldn't be opened ({e})")),
        };
        if let Inner::Unreadable(reason) = &inner {
            log::warn!("Can't use {}: {reason}", path.display());
        }
        Self {
            path,
            kdf,
            inner: Mutex::new(inner),
            sessions: Mutex::new(0),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn status(&self) -> Status {
        let (state, stored, problem) = match &*self.inner() {
            Inner::Missing => (State::Missing, Vec::new(), None),
            Inner::Locked => (State::Locked, Vec::new(), None),
            Inner::Unreadable(reason) => (
                State::Unreadable,
                Vec::new(),
                Some(VaultError::Unreadable(reason.clone()).to_string()),
            ),
            Inner::Unlocked(open) => (State::Unlocked, open.stored.iter().cloned().collect(), None),
        };
        Status {
            state,
            stored,
            problem,
            path: self.path.display().to_string(),
        }
    }

    pub fn is_unlocked(&self) -> bool {
        matches!(*self.inner(), Inner::Unlocked(_))
    }

    /// Which unlock this is, while unlocked. Idle checks use it.
    pub fn session(&self) -> Option<u64> {
        match &*self.inner() {
            Inner::Unlocked(open) => Some(open.session),
            _ => None,
        }
    }

    /// Create an empty vault locked with `password`, and leave it unlocked.
    pub fn create(&self, storage: &dyn Storage, password: &str, now: Instant) -> Result<(), VaultError> {
        if !matches!(*self.inner(), Inner::Missing) {
            return Err(VaultError::Exists);
        }
        let salt: [u8; SALT_LEN] = random()?;
        let key = derive_key(password, &salt, self.kdf)?;
        let sealed = seal(&key, self.kdf, &salt, &Contents::default())?;
        let mut inner = self.inner();
        if !matches!(*inner, Inner::Missing) {
            return Err(VaultError::Exists);
        }
        // A vault put there since vrrl started is never written over.
        if !matches!(storage.read_bytes(&self.path), Ok(None)) {
            *inner = Inner::Locked;
            return Err(VaultError::Exists);
        }
        write(storage, &self.path, &sealed)?;
        *inner = self.opened(key, sealed, BTreeSet::new(), now);
        Ok(())
    }

    /// Start over with an empty vault locked with `password`, for when the
    /// master password is forgotten or the file is damaged. The old file is
    /// kept beside it (`vault.old.bin`, `vault.old-2.bin`, …), never deleted.
    /// Returns where it went.
    pub fn replace(&self, storage: &dyn Storage, password: &str, now: Instant) -> Result<Option<PathBuf>, VaultError> {
        let kept = match storage.read_bytes(&self.path) {
            Ok(None) => None,
            Ok(Some(_)) => {
                let aside = self.free_old_path(storage)?;
                storage
                    .rename(&self.path, &aside)
                    .map_err(|e| VaultError::Failed(format!("vrrl couldn't move the old vault aside: {e}")))?;
                log::info!("Kept the old vault as {}", aside.display());
                Some(aside)
            }
            Err(e) => return Err(VaultError::Failed(format!("vrrl couldn't read the vault file: {e}"))),
        };
        *self.inner() = Inner::Missing;
        self.create(storage, password, now)?;
        Ok(kept)
    }

    fn free_old_path(&self, storage: &dyn Storage) -> Result<PathBuf, VaultError> {
        (1..1000)
            .map(|n| {
                let name = if n == 1 { "vault.old.bin".to_owned() } else { format!("vault.old-{n}.bin") };
                self.path.with_file_name(name)
            })
            .find(|candidate| matches!(storage.read_bytes(candidate), Ok(None)))
            .ok_or_else(|| VaultError::Failed("vrrl found no free name to keep the old vault under.".to_owned()))
    }

    /// Unlock with `password`. Already unlocked is fine.
    pub fn unlock(&self, storage: &dyn Storage, password: &str, now: Instant) -> Result<(), VaultError> {
        if self.is_unlocked() {
            return Ok(());
        }
        let bytes = storage
            .read_bytes(&self.path)
            .map_err(|e| VaultError::Failed(format!("vrrl couldn't read the vault file: {e}")))?
            .ok_or(VaultError::Missing)?;
        let sealed = Sealed::parse(&bytes)?;
        let key = derive_key(password, sealed.salt, sealed.kdf)?;
        let contents = sealed.open(&key)?;
        let stored = contents.secrets.keys().cloned().collect();
        let mut inner = self.inner();
        if !matches!(*inner, Inner::Unlocked(_)) {
            *inner = self.opened(key, bytes, stored, now);
        }
        Ok(())
    }

    /// Lock, forgetting the key. Returns whether it was unlocked.
    pub fn lock(&self) -> bool {
        let mut inner = self.inner();
        if matches!(*inner, Inner::Unlocked(_)) {
            *inner = Inner::Locked;
            true
        } else {
            false
        }
    }

    /// The password stored under `secret_ref`.
    pub fn secret(&self, secret_ref: &str, now: Instant) -> Result<Zeroizing<String>, VaultError> {
        let mut inner = self.inner();
        let open = unlocked(&mut inner)?;
        open.last_used = now;
        let contents = Sealed::parse(&open.sealed)?.open(&open.key)?;
        contents.secrets.get(secret_ref).cloned().ok_or(VaultError::NotStored)
    }

    /// Store the passwords in `set` and drop those under the refs in
    /// `remove`, in one write.
    pub fn update(
        &self,
        storage: &dyn Storage,
        set: &BTreeMap<String, Zeroizing<String>>,
        remove: &BTreeSet<String>,
        now: Instant,
    ) -> Result<(), VaultError> {
        let mut inner = self.inner();
        let open = unlocked(&mut inner)?;
        open.last_used = now;
        let sealed = Sealed::parse(&open.sealed)?;
        let (kdf, salt) = (sealed.kdf, sealed.salt.to_vec());
        let mut contents = sealed.open(&open.key)?;
        contents.secrets.retain(|secret_ref, _| !remove.contains(secret_ref));
        for (secret_ref, password) in set {
            contents.secrets.insert(secret_ref.clone(), password.clone());
        }
        let bytes = seal(&open.key, kdf, &salt, &contents)?;
        write(storage, &self.path, &bytes)?;
        open.sealed = bytes;
        open.stored = contents.secrets.keys().cloned().collect();
        Ok(())
    }

    /// Lock the vault with `new` instead of `current`. The passwords stay.
    pub fn change_password(
        &self,
        storage: &dyn Storage,
        current: &str,
        new: &str,
        now: Instant,
    ) -> Result<(), VaultError> {
        // Deriving keys takes a moment: do it without holding the lock.
        let (bytes, session) = match &*self.inner() {
            Inner::Unlocked(open) => (open.sealed.clone(), open.session),
            _ => return Err(VaultError::Locked),
        };
        let sealed = Sealed::parse(&bytes)?;
        let contents = sealed.open(&derive_key(current, sealed.salt, sealed.kdf)?)?;
        let salt: [u8; SALT_LEN] = random()?;
        let key = derive_key(new, &salt, self.kdf)?;
        let resealed = seal(&key, self.kdf, &salt, &contents)?;

        let mut inner = self.inner();
        let open = unlocked(&mut inner)?;
        if open.session != session {
            return Err(VaultError::Locked);
        }
        write(storage, &self.path, &resealed)?;
        open.key = key;
        open.sealed = resealed;
        open.last_used = now;
        Ok(())
    }

    /// Lock the vault if unlock `session` has gone unused for `timeout`.
    pub fn lock_if_idle(&self, session: u64, now: Instant, timeout: Duration) -> Idle {
        let mut inner = self.inner();
        let Inner::Unlocked(open) = &*inner else {
            return Idle::Over;
        };
        if open.session != session {
            return Idle::Over;
        }
        let idle = now.saturating_duration_since(open.last_used);
        if idle < timeout {
            return Idle::Remaining(timeout - idle);
        }
        *inner = Inner::Locked;
        Idle::LockedNow
    }

    fn opened(&self, key: Key, sealed: Vec<u8>, stored: BTreeSet<String>, now: Instant) -> Inner {
        let mut sessions = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        *sessions += 1;
        Inner::Unlocked(Open {
            key,
            sealed,
            stored,
            last_used: now,
            session: *sessions,
        })
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn unlocked(inner: &mut Inner) -> Result<&mut Open, VaultError> {
    match inner {
        Inner::Unlocked(open) => Ok(open),
        Inner::Missing => Err(VaultError::Missing),
        Inner::Locked => Err(VaultError::Locked),
        Inner::Unreadable(reason) => Err(VaultError::Unreadable(reason.clone())),
    }
}

fn write(storage: &dyn Storage, path: &Path, bytes: &[u8]) -> Result<(), VaultError> {
    storage
        .write_bytes_atomic(path, bytes)
        .map_err(|e| VaultError::Failed(format!("vrrl couldn't write {}: {e}", path.display())))
}

fn reason(error: VaultError) -> String {
    match error {
        VaultError::Unreadable(reason) => reason,
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::platform::fake::FakeStorage;

    /// Argon2's smallest settings, so tests run fast.
    const CHEAP: Kdf = Kdf {
        memory_kib: 8,
        passes: 1,
        lanes: 1,
    };

    fn path() -> PathBuf {
        PathBuf::from("config").join(FILE_NAME)
    }

    fn vault(storage: &FakeStorage) -> Vault {
        Vault::load(storage, path(), CHEAP)
    }

    fn secrets(pairs: &[(&str, &str)]) -> BTreeMap<String, Zeroizing<String>> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Zeroizing::new((*v).to_owned())))
            .collect()
    }

    fn refs(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|r| (*r).to_owned()).collect()
    }

    /// A vault holding `bank` → `hunter2`, locked with `correct horse`.
    fn stored_vault(storage: &FakeStorage) -> Vault {
        let vault = vault(storage);
        let now = Instant::now();
        vault.create(storage, "correct horse", now).expect("creates");
        vault
            .update(storage, &secrets(&[("bank", "hunter2")]), &BTreeSet::new(), now)
            .expect("stores");
        vault.lock();
        vault
    }

    #[test]
    fn a_missing_file_means_no_vault_yet() {
        let storage = FakeStorage::default();
        let vault = vault(&storage);
        assert_eq!(vault.status().state, State::Missing);
        let error = vault.unlock(&storage, "anything", Instant::now()).expect_err("nothing to unlock");
        assert_eq!(error, VaultError::Missing);
    }

    #[test]
    fn creating_writes_a_vault_and_leaves_it_unlocked() {
        let storage = FakeStorage::default();
        let vault = vault(&storage);
        vault.create(&storage, "correct horse", Instant::now()).expect("creates");
        assert_eq!(vault.status().state, State::Unlocked);
        let bytes = storage.bytes(&path()).expect("written");
        assert!(bytes.starts_with(MAGIC));
        assert_eq!(Vault::load(&storage, path(), CHEAP).status().state, State::Locked);
    }

    #[test]
    fn wont_create_over_an_existing_vault() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        let before = storage.bytes(&path());
        assert_eq!(vault.create(&storage, "other", Instant::now()), Err(VaultError::Exists));
        assert_eq!(storage.bytes(&path()), before);
    }

    #[test]
    fn wont_create_over_a_vault_that_appeared_since_starting() {
        let storage = FakeStorage::default();
        let vault = vault(&storage);
        let other = FakeStorage::default();
        stored_vault(&other);
        let theirs = other.bytes(&path()).expect("written");
        lock_files(&storage).insert(path(), theirs.clone());

        assert_eq!(vault.create(&storage, "mine", Instant::now()), Err(VaultError::Exists));
        assert_eq!(storage.bytes(&path()), Some(theirs));
        assert_eq!(vault.status().state, State::Locked);
    }

    #[test]
    fn round_trips_a_password() {
        let storage = FakeStorage::default();
        stored_vault(&storage);
        let reopened = vault(&storage);
        reopened.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        assert_eq!(reopened.secret("bank", Instant::now()).expect("stored").as_str(), "hunter2");
        assert_eq!(reopened.status().stored, ["bank"]);
    }

    #[test]
    fn the_file_never_holds_the_password_in_the_clear() {
        let storage = FakeStorage::default();
        stored_vault(&storage);
        let bytes = storage.bytes(&path()).expect("written");
        assert!(!bytes.windows(7).any(|w| w == b"hunter2"));
        assert!(!bytes.windows(4).any(|w| w == b"bank"));
    }

    /// The file's length once `password` is stored under `bank`.
    fn file_len_with(password: &str) -> usize {
        let storage = FakeStorage::default();
        let vault = vault(&storage);
        let now = Instant::now();
        vault.create(&storage, "correct horse", now).expect("creates");
        vault
            .update(&storage, &secrets(&[("bank", password)]), &BTreeSet::new(), now)
            .expect("stores");
        storage.bytes(&path()).expect("written").len()
    }

    #[test]
    fn the_file_size_doesnt_tell_how_long_a_password_is() {
        let smallest = HEADER_LEN + 1024 + TAG_LEN;
        assert_eq!(file_len_with("a"), smallest);
        assert_eq!(file_len_with("password123"), smallest);
        assert_eq!(file_len_with(&"x".repeat(900)), smallest);
    }

    #[test]
    fn an_empty_vault_is_padded_too() {
        let storage = FakeStorage::default();
        vault(&storage).create(&storage, "correct horse", Instant::now()).expect("creates");
        assert_eq!(storage.bytes(&path()).expect("written").len(), HEADER_LEN + 1024 + TAG_LEN);
    }

    #[test]
    fn more_than_the_smallest_size_holds_pads_to_the_next_power_of_two() {
        let around = r#"{"secrets":{"bank":""}}"#.len();
        assert_eq!(file_len_with(&"x".repeat(1024 - around)), HEADER_LEN + 1024 + TAG_LEN);
        assert_eq!(file_len_with(&"x".repeat(1025 - around)), HEADER_LEN + 2048 + TAG_LEN);
        assert_eq!(file_len_with(&"x".repeat(3000)), HEADER_LEN + 4096 + TAG_LEN);
    }

    #[test]
    fn a_long_padded_password_round_trips() {
        let storage = FakeStorage::default();
        let vault = vault(&storage);
        let long = "é\"\\".repeat(400);
        let now = Instant::now();
        vault.create(&storage, "correct horse", now).expect("creates");
        vault
            .update(&storage, &secrets(&[("bank", long.as_str())]), &BTreeSet::new(), now)
            .expect("stores");

        let reopened = Vault::load(&storage, path(), CHEAP);
        reopened.unlock(&storage, "correct horse", now).expect("unlocks");
        assert_eq!(reopened.secret("bank", now).expect("stored").as_str(), long);
    }

    #[test]
    fn opens_a_vault_saved_before_padding_and_pads_it_at_the_next_save() {
        let salt = [7u8; SALT_LEN];
        let key = derive_key("correct horse", &salt, CHEAP).expect("derives");
        let unpadded = seal_plain(&key, CHEAP, &salt, br#"{"secrets":{"bank":"hunter2"}}"#).expect("seals");
        let storage = FakeStorage::default();
        lock_files(&storage).insert(path(), unpadded);

        let vault = vault(&storage);
        let now = Instant::now();
        vault.unlock(&storage, "correct horse", now).expect("unlocks");
        assert_eq!(vault.secret("bank", now).expect("stored").as_str(), "hunter2");
        vault
            .update(&storage, &secrets(&[("router", "admin1")]), &BTreeSet::new(), now)
            .expect("stores");
        assert_eq!(storage.bytes(&path()).expect("written").len(), HEADER_LEN + 1024 + TAG_LEN);
    }

    #[test]
    fn rejects_a_wrong_master_password() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        assert_eq!(vault.unlock(&storage, "wrong horse", Instant::now()), Err(VaultError::WrongPassword));
        assert_eq!(vault.status().state, State::Locked);
    }

    #[test]
    fn rejects_a_file_changed_anywhere() {
        let storage = FakeStorage::default();
        stored_vault(&storage);
        let original = storage.bytes(&path()).expect("written");
        // A byte of the salt (header), the nonce, and the ciphertext.
        for at in [25, HEADER_LEN - 1, original.len() - 1] {
            let mut tampered = original.clone();
            tampered[at] ^= 1;
            lock_files(&storage).insert(path(), tampered);
            let vault = vault(&storage);
            assert_eq!(
                vault.unlock(&storage, "correct horse", Instant::now()),
                Err(VaultError::WrongPassword),
                "byte {at}"
            );
        }
    }

    fn lock_files(storage: &FakeStorage) -> std::sync::MutexGuard<'_, std::collections::HashMap<PathBuf, Vec<u8>>> {
        crate::platform::lock(&storage.files)
    }

    #[test]
    fn a_file_that_isnt_a_vault_is_unreadable() {
        let storage = FakeStorage::with_file(&path(), "{ \"not\": \"a vault\" }");
        let status = vault(&storage).status();
        assert_eq!(status.state, State::Unreadable);
        assert_eq!(status.problem.as_deref(), Some("vrrl can't read its vault file: it isn't a vrrl vault."));
    }

    #[test]
    fn a_cut_short_file_is_unreadable() {
        let storage = FakeStorage::default();
        lock_files(&storage).insert(path(), MAGIC.to_vec());
        assert_eq!(vault(&storage).status().problem.as_deref(), Some("vrrl can't read its vault file: it's cut short."));
    }

    #[test]
    fn a_vault_from_a_newer_vrrl_is_unreadable() {
        let storage = FakeStorage::default();
        stored_vault(&storage);
        let mut bytes = storage.bytes(&path()).expect("written");
        bytes[8..10].copy_from_slice(&2u16.to_le_bytes());
        lock_files(&storage).insert(path(), bytes);
        let problem = vault(&storage).status().problem.expect("explains");
        assert!(problem.contains("newer version of vrrl"), "{problem}");
    }

    #[test]
    fn refuses_key_settings_that_would_take_too_much_memory() {
        let storage = FakeStorage::default();
        stored_vault(&storage);
        let mut bytes = storage.bytes(&path()).expect("written");
        bytes[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
        lock_files(&storage).insert(path(), bytes);
        let problem = vault(&storage).status().problem.expect("explains");
        assert!(problem.contains("out of range"), "{problem}");
    }

    #[test]
    fn writes_the_key_settings_it_was_given() {
        let storage = FakeStorage::default();
        stored_vault(&storage);
        let bytes = storage.bytes(&path()).expect("written");
        let sealed = Sealed::parse(&bytes).expect("parses");
        assert_eq!(sealed.kdf, CHEAP);
    }

    #[test]
    fn every_save_uses_a_fresh_nonce() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        let first = storage.bytes(&path()).expect("written");
        vault.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        vault
            .update(&storage, &secrets(&[("bank", "hunter2")]), &BTreeSet::new(), Instant::now())
            .expect("stores");
        let second = storage.bytes(&path()).expect("written");
        assert_eq!(first[..22 + SALT_LEN], second[..22 + SALT_LEN], "same header and salt");
        assert_ne!(first[22 + SALT_LEN..HEADER_LEN], second[22 + SALT_LEN..HEADER_LEN], "new nonce");
    }

    #[test]
    fn locked_vaults_give_nothing_away() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        assert_eq!(vault.secret("bank", Instant::now()), Err(VaultError::Locked));
        assert!(vault.status().stored.is_empty());
        let no_change = vault.update(&storage, &secrets(&[("x", "y")]), &BTreeSet::new(), Instant::now());
        assert_eq!(no_change, Err(VaultError::Locked));
    }

    #[test]
    fn a_ref_without_a_password_isnt_stored() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        vault.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        assert_eq!(vault.secret("router", Instant::now()), Err(VaultError::NotStored));
    }

    #[test]
    fn updates_set_and_remove_in_one_write() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        vault.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        vault
            .update(&storage, &secrets(&[("router", "admin1"), ("bank", "new-pin")]), &refs(&["gone"]), Instant::now())
            .expect("stores");
        vault.update(&storage, &BTreeMap::new(), &refs(&["router"]), Instant::now()).expect("removes");

        let reopened = Vault::load(&storage, path(), CHEAP);
        reopened.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        assert_eq!(reopened.status().stored, ["bank"]);
        assert_eq!(reopened.secret("bank", Instant::now()).expect("stored").as_str(), "new-pin");
    }

    #[test]
    fn a_failed_write_keeps_the_vault_as_it_was() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        vault.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        storage.fail_writes.store(true, Ordering::Relaxed);
        let result = vault.update(&storage, &secrets(&[("router", "admin1")]), &BTreeSet::new(), Instant::now());
        assert!(matches!(result, Err(VaultError::Failed(_))));
        assert_eq!(vault.status().stored, ["bank"]);
    }

    #[test]
    fn changing_the_master_password_keeps_the_passwords() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        vault.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        assert_eq!(
            vault.change_password(&storage, "wrong", "battery staple", Instant::now()),
            Err(VaultError::WrongPassword)
        );
        vault
            .change_password(&storage, "correct horse", "battery staple", Instant::now())
            .expect("changes");
        assert_eq!(vault.secret("bank", Instant::now()).expect("still there").as_str(), "hunter2");

        let reopened = Vault::load(&storage, path(), CHEAP);
        assert_eq!(
            reopened.unlock(&storage, "correct horse", Instant::now()),
            Err(VaultError::WrongPassword)
        );
        reopened.unlock(&storage, "battery staple", Instant::now()).expect("unlocks");
        assert_eq!(reopened.secret("bank", Instant::now()).expect("stored").as_str(), "hunter2");
    }

    #[test]
    fn starting_over_keeps_the_old_file() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        let old = storage.bytes(&path()).expect("written");

        let kept = vault.replace(&storage, "new start", Instant::now()).expect("replaces");
        let first_aside = PathBuf::from("config").join("vault.old.bin");
        assert_eq!(kept.as_deref(), Some(first_aside.as_path()));
        assert_eq!(storage.bytes(&first_aside), Some(old));
        assert_eq!(vault.status().state, State::Unlocked);
        assert!(vault.status().stored.is_empty());

        vault.replace(&storage, "again", Instant::now()).expect("replaces");
        assert!(storage.bytes(&PathBuf::from("config").join("vault.old-2.bin")).is_some());
    }

    #[test]
    fn starting_over_replaces_an_unreadable_file() {
        let storage = FakeStorage::with_file(&path(), "garbage");
        let vault = vault(&storage);
        assert_eq!(vault.status().state, State::Unreadable);
        vault.replace(&storage, "new start", Instant::now()).expect("replaces");
        assert_eq!(vault.status().state, State::Unlocked);
        assert_eq!(
            storage.file(&PathBuf::from("config").join("vault.old.bin")).as_deref(),
            Some("garbage")
        );
    }

    #[test]
    fn locks_after_going_unused_for_the_timeout() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        let start = Instant::now();
        let timeout = Duration::from_secs(15 * 60);
        vault.unlock(&storage, "correct horse", start).expect("unlocks");
        let session = vault.session().expect("unlocked");

        let later = start + Duration::from_secs(10 * 60);
        assert_eq!(
            vault.lock_if_idle(session, later, timeout),
            Idle::Remaining(Duration::from_secs(5 * 60))
        );
        // Using it starts the count again.
        vault.secret("bank", later).expect("stored");
        let after_use = later + Duration::from_secs(10 * 60);
        assert_eq!(
            vault.lock_if_idle(session, after_use, timeout),
            Idle::Remaining(Duration::from_secs(5 * 60))
        );
        assert_eq!(vault.lock_if_idle(session, after_use + Duration::from_secs(5 * 60), timeout), Idle::LockedNow);
        assert_eq!(vault.status().state, State::Locked);
    }

    #[test]
    fn an_idle_check_from_an_earlier_unlock_is_over() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        let now = Instant::now();
        vault.unlock(&storage, "correct horse", now).expect("unlocks");
        let first = vault.session().expect("unlocked");
        vault.lock();
        assert_eq!(vault.lock_if_idle(first, now, Duration::ZERO), Idle::Over);
        vault.unlock(&storage, "correct horse", now).expect("unlocks");
        assert_eq!(vault.lock_if_idle(first, now + Duration::from_secs(3600), Duration::ZERO), Idle::Over);
        assert!(vault.is_unlocked());
    }

    #[test]
    fn errors_reach_the_frontend_with_a_kind_and_a_message() {
        assert_eq!(
            serde_json::to_value(VaultError::WrongPassword).expect("serializes"),
            serde_json::json!({ "kind": "wrongPassword", "message": "Wrong master password. Try again." })
        );
        assert_eq!(
            serde_json::to_value(VaultError::Unreadable("it's cut short".into())).expect("serializes"),
            serde_json::json!({ "kind": "unreadable", "message": "vrrl can't read its vault file: it's cut short." })
        );
    }

    #[test]
    fn an_unreadable_vault_says_why_instead_of_locked() {
        let storage = FakeStorage::with_file(&path(), "garbage");
        let vault = vault(&storage);
        assert_eq!(
            vault.secret("bank", Instant::now()),
            Err(VaultError::Unreadable("it isn't a vrrl vault".into()))
        );
        assert_eq!(
            vault.unlock(&storage, "correct horse", Instant::now()),
            Err(VaultError::Unreadable("it isn't a vrrl vault".into()))
        );
    }

    #[test]
    fn locking_reports_whether_it_was_unlocked() {
        let storage = FakeStorage::default();
        let vault = stored_vault(&storage);
        assert!(!vault.lock());
        vault.unlock(&storage, "correct horse", Instant::now()).expect("unlocks");
        assert!(vault.lock());
        assert_eq!(vault.status().state, State::Locked);
    }
}
