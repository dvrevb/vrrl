//! Telling whether the clipboard still holds what vrrl put there, so vrrl
//! never overwrites or clears something the user copied in the meantime.

use std::hash::{BuildHasher, RandomState};
use std::sync::{Mutex, OnceLock};

use crate::platform::{Clipboard, lock};

/// What the clipboard looked like right after vrrl wrote to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The platform's change counter, which moves on every write.
    Marker(u64),
    /// Without a counter: a hash of the text vrrl wrote.
    Text(u64),
}

impl Mark {
    /// Remember the clipboard right after vrrl put `text` on it.
    pub fn of(clipboard: &dyn Clipboard, text: &str) -> Self {
        match clipboard.change_marker() {
            Some(marker) => Mark::Marker(marker),
            None => Mark::Text(hash(text)),
        }
    }

    /// Whether nothing else has written to the clipboard since. Without a
    /// counter, text that reads the same counts as unchanged.
    pub fn still_there(&self, clipboard: &dyn Clipboard) -> bool {
        match *self {
            Mark::Marker(marker) => clipboard.change_marker() == Some(marker),
            Mark::Text(expected) => match clipboard.text() {
                Ok(Some(text)) => hash(&text) == expected,
                Ok(None) => false,
                Err(e) => {
                    log::warn!("Couldn't read the clipboard: {e:#}");
                    false
                }
            },
        }
    }
}

/// Keyed per run, so the hash kept for a copied password can't be looked up
/// in a precomputed table.
fn hash(text: &str) -> u64 {
    static KEYS: OnceLock<RandomState> = OnceLock::new();
    KEYS.get_or_init(RandomState::new).hash_one(text)
}

/// The password vrrl last put on the clipboard, which it clears again after
/// a while, when the vault locks, and when vrrl quits. Whatever the user
/// copied since is left alone.
#[derive(Default)]
pub struct SecretClip {
    pending: Mutex<Option<(u64, Mark)>>,
    copies: Mutex<u64>,
}

impl SecretClip {
    /// Put `secret` on the clipboard. Returns the copy's number for `expire`.
    pub fn copy(&self, clipboard: &dyn Clipboard, secret: &str) -> anyhow::Result<u64> {
        clipboard.set_secret(secret)?;
        let mark = Mark::of(clipboard, secret);
        let mut copies = lock(&self.copies);
        *copies += 1;
        *lock(&self.pending) = Some((*copies, mark));
        Ok(*copies)
    }

    /// Time's up for copy number `copy`: clear it if it's still the last
    /// password copied and still on the clipboard. Returns whether it cleared.
    pub fn expire(&self, clipboard: &dyn Clipboard, copy: u64) -> bool {
        let mut pending = lock(&self.pending);
        match *pending {
            Some((number, _)) if number == copy => clear(clipboard, pending.take()),
            _ => false,
        }
    }

    /// Clear the last copied password now, if it's still on the clipboard.
    pub fn clear_now(&self, clipboard: &dyn Clipboard) -> bool {
        let taken = lock(&self.pending).take();
        clear(clipboard, taken)
    }
}

fn clear(clipboard: &dyn Clipboard, pending: Option<(u64, Mark)>) -> bool {
    let Some((_, mark)) = pending else { return false };
    if !mark.still_there(clipboard) {
        return false;
    }
    match clipboard.clear() {
        Ok(()) => true,
        Err(e) => {
            log::warn!("Couldn't clear the copied password from the clipboard: {e:#}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use crate::platform::fake::FakeClipboard;

    #[test]
    fn a_counter_that_hasnt_moved_means_still_there() {
        let clipboard = FakeClipboard::with_marker();
        clipboard.set_text("snippet").expect("writes");
        let mark = Mark::of(&clipboard, "snippet");
        assert!(matches!(mark, Mark::Marker(_)));
        assert!(mark.still_there(&clipboard));
    }

    #[test]
    fn any_later_write_moves_the_counter() {
        let clipboard = FakeClipboard::with_marker();
        clipboard.set_text("snippet").expect("writes");
        let mark = Mark::of(&clipboard, "snippet");
        // Even the same text, copied again by the user, is theirs now.
        clipboard.set_text("snippet").expect("writes");
        assert!(!mark.still_there(&clipboard));
    }

    #[test]
    fn without_a_counter_the_text_decides() {
        let clipboard = FakeClipboard::without_marker();
        clipboard.set_text("snippet").expect("writes");
        let mark = Mark::of(&clipboard, "snippet");
        assert!(matches!(mark, Mark::Text(_)));
        assert!(mark.still_there(&clipboard));

        clipboard.set_text("something else").expect("writes");
        assert!(!mark.still_there(&clipboard));
    }

    #[test]
    fn without_a_counter_an_empty_clipboard_isnt_ours() {
        let clipboard = FakeClipboard::without_marker();
        clipboard.set_text("snippet").expect("writes");
        let mark = Mark::of(&clipboard, "snippet");
        *crate::platform::lock(&clipboard.text) = None;
        assert!(!mark.still_there(&clipboard));
    }

    #[test]
    fn a_copied_password_goes_on_as_a_secret() {
        let clipboard = FakeClipboard::with_marker();
        SecretClip::default().copy(&clipboard, "hunter2").expect("copies");
        assert_eq!(lock(&clipboard.text).as_deref(), Some("hunter2"));
        assert!(clipboard.secret.load(Ordering::Relaxed));
    }

    #[test]
    fn clears_the_password_when_its_time_is_up() {
        for clipboard in [FakeClipboard::with_marker(), FakeClipboard::without_marker()] {
            let clip = SecretClip::default();
            let copy = clip.copy(&clipboard, "hunter2").expect("copies");
            assert!(clip.expire(&clipboard, copy));
            assert_eq!(*lock(&clipboard.text), None);
        }
    }

    #[test]
    fn leaves_what_the_user_copied_since() {
        for clipboard in [FakeClipboard::with_marker(), FakeClipboard::without_marker()] {
            let clip = SecretClip::default();
            let copy = clip.copy(&clipboard, "hunter2").expect("copies");
            clipboard.set_text("a link").expect("writes");
            assert!(!clip.expire(&clipboard, copy));
            assert_eq!(lock(&clipboard.text).as_deref(), Some("a link"));
        }
    }

    #[test]
    fn an_earlier_copys_timer_leaves_a_later_password_for_its_own() {
        let clipboard = FakeClipboard::with_marker();
        let clip = SecretClip::default();
        let first = clip.copy(&clipboard, "hunter2").expect("copies");
        let second = clip.copy(&clipboard, "admin1").expect("copies");
        assert!(!clip.expire(&clipboard, first));
        assert_eq!(lock(&clipboard.text).as_deref(), Some("admin1"));
        assert!(clip.expire(&clipboard, second));
        assert_eq!(*lock(&clipboard.text), None);
    }

    #[test]
    fn clears_now_on_lock_but_only_once() {
        let clipboard = FakeClipboard::with_marker();
        let clip = SecretClip::default();
        let copy = clip.copy(&clipboard, "hunter2").expect("copies");
        assert!(clip.clear_now(&clipboard));
        assert_eq!(*lock(&clipboard.text), None);
        assert!(!clip.expire(&clipboard, copy));
        assert!(!clip.clear_now(&clipboard));
    }
}
