//! Websites' own icons: the site's `/favicon.ico`, kept in a cache folder
//! and asked for again once it's a month old.
//!
//! A kept icon is 8 bytes of when it was fetched (seconds since 1970,
//! little-endian) followed by the image as the site sent it.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use url::Url;

use super::model::{Item, ItemKind};
use crate::platform::{Storage, Web};

/// The cache folder's subfolder for site icons.
pub const FOLDER: &str = "site-icons";
/// An icon larger than this is refused.
pub const LIMIT: usize = 256 * 1024;
/// How long a kept icon is used before the site is asked again.
pub const REFRESH_AFTER: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Where a website's icon comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// `https://github.com`: what icons are known by while vrrl runs.
    pub origin: String,
    /// `https://github.com/favicon.ico`.
    pub icon_url: String,
    /// The file it's kept in: the port first, so no name is one Windows
    /// reserves (`con.example.com` would start with `CON`).
    pub file_name: String,
}

/// The site a web address belongs to, for http and https addresses with a
/// host. Anything else (`mailto:`, `ms-settings:`) has no site icon.
pub fn site_of(address: &str) -> Option<Site> {
    let url = Url::parse(address.trim()).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str().filter(|host| !host.is_empty())?;
    let port = url.port_or_known_default()?;
    let file_name = format!("{port}_{host}")
        .chars()
        .map(|c| match c {
            'a'..='z' | '0'..='9' | '.' | '-' | '_' => c,
            'A'..='Z' => c.to_ascii_lowercase(),
            _ => '_',
        })
        .collect();
    let origin = url.origin().ascii_serialization();
    Some(Site {
        icon_url: format!("{origin}/favicon.ico"),
        origin,
        file_name,
    })
}

/// Whether a website item in `root` belongs to `site`. Only those sites are
/// asked for an icon: never one for an address still being typed in
/// Settings, nor one the webview names on its own.
pub fn is_listed(root: &Item, site: &Site) -> bool {
    let mut listed = false;
    root.walk(&mut |item| {
        if let ItemKind::Website { url, .. } = &item.kind {
            listed |= site_of(url).is_some_and(|s| s.origin == site.origin);
        }
    });
    listed
}

/// What looking for a site's icon found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The icon, as a `data:` URL.
    Icon(String),
    /// The site has no icon vrrl can show.
    Nothing,
    /// The site couldn't be reached and no icon is kept: worth asking again.
    Unreachable,
}

/// The site's icon: the one kept in `folder` while it's less than a month
/// old, else a fresh one from the site, which is then kept. When the site
/// can't be reached or no longer has one, a kept icon is still used.
pub fn look_up(web: &dyn Web, storage: &dyn Storage, folder: &Path, site: &Site, now: SystemTime) -> Found {
    let path = folder.join(&site.file_name);
    let kept = match storage.read_bytes(&path) {
        Ok(bytes) => bytes.and_then(|bytes| unpack(&bytes)),
        Err(e) => {
            log::debug!("Couldn't read the kept icon of {}: {e}", site.origin);
            None
        }
    };
    if let Some((fetched, image)) = &kept
        && !is_stale(*fetched, now)
        && image_type(image).is_some()
    {
        return found(image);
    }
    let fallback = |missing: Found| kept.as_ref().map_or(missing, |(_, image)| found(image));
    match web.get(&site.icon_url, LIMIT) {
        Ok(Some(body)) if image_type(&body).is_some() => {
            if let Err(e) = storage.write_bytes_atomic(&path, &pack(now, &body)) {
                log::warn!("Couldn't keep the icon of {}: {e}", site.origin);
            }
            found(&body)
        }
        Ok(_) => fallback(Found::Nothing),
        Err(e) => {
            log::debug!("Couldn't fetch {}: {e:#}", site.icon_url);
            fallback(Found::Unreachable)
        }
    }
}

fn found(image: &[u8]) -> Found {
    match image_type(image) {
        Some(mime) => Found::Icon(format!("data:{mime};base64,{}", STANDARD.encode(image))),
        None => Found::Nothing,
    }
}

/// The image's type, from its first bytes, for the formats every webview
/// shows. Whatever the server claims it is doesn't count: a site that
/// answers every address with a page sends HTML here.
pub fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.len() > 6 && bytes.starts_with(&[0, 0, 1, 0]) && bytes[4..6] != [0, 0] {
        // An icon directory with at least one image.
        Some("image/x-icon")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

/// A kept icon older than a month, or dated in the future (the clock was
/// changed), is asked for again.
fn is_stale(fetched: SystemTime, now: SystemTime) -> bool {
    match now.duration_since(fetched) {
        Ok(age) => age >= REFRESH_AFTER,
        Err(_) => true,
    }
}

fn pack(fetched: SystemTime, image: &[u8]) -> Vec<u8> {
    let seconds = fetched.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut bytes = Vec::with_capacity(8 + image.len());
    bytes.extend_from_slice(&seconds.to_le_bytes());
    bytes.extend_from_slice(image);
    bytes
}

fn unpack(bytes: &[u8]) -> Option<(SystemTime, Vec<u8>)> {
    let (seconds, image) = bytes.split_first_chunk::<8>()?;
    let fetched = UNIX_EPOCH.checked_add(Duration::from_secs(u64::from_le_bytes(*seconds)))?;
    Some((fetched, image.to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::fake::{FakeStorage, FakeWeb};
    use crate::platform::lock;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n rest of the image";
    const ICO: &[u8] = &[0, 0, 1, 0, 1, 0, 16, 16, 0, 0];
    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    fn github() -> Site {
        site_of("https://github.com/dvrevb/vrrl").expect("a site")
    }

    fn folder() -> &'static Path {
        Path::new("cache/site-icons")
    }

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    fn png_url() -> String {
        format!("data:image/png;base64,{}", STANDARD.encode(PNG))
    }

    /// Storage holding the icon `image`, fetched `age` before `now()`.
    fn kept(image: &[u8], age: Duration) -> FakeStorage {
        let storage = FakeStorage::default();
        let path = folder().join(github().file_name);
        lock(&storage.files).insert(path, pack(now() - age, image));
        storage
    }

    #[test]
    fn a_site_is_its_scheme_host_and_port() {
        let site = github();
        assert_eq!(site.origin, "https://github.com");
        assert_eq!(site.icon_url, "https://github.com/favicon.ico");
        assert_eq!(site.file_name, "443_github.com");

        let local = site_of(" http://LocalHost:8080/app?x=1 ").expect("a site");
        assert_eq!(local.origin, "http://localhost:8080");
        assert_eq!(local.icon_url, "http://localhost:8080/favicon.ico");
        assert_eq!(local.file_name, "8080_localhost");
    }

    #[test]
    fn file_names_keep_only_safe_characters() {
        let site = site_of("http://[::1]:3000/").expect("a site");
        assert_eq!(site.file_name, "3000____1_");
        assert_eq!(site_of("https://con.example.com").expect("a site").file_name, "443_con.example.com");
    }

    #[test]
    fn only_web_addresses_have_a_site() {
        assert_eq!(site_of("mailto:me@example.com"), None);
        assert_eq!(site_of("ms-settings:display"), None);
        assert_eq!(site_of("file:///C:/Users"), None);
        assert_eq!(site_of("github.com"), None);
        assert_eq!(site_of(""), None);
    }

    fn website(id: &str, url: &str) -> Item {
        Item {
            id: id.into(),
            label: id.into(),
            icon: None,
            platforms: Vec::new(),
            kind: ItemKind::Website {
                url: url.into(),
                browser: None,
            },
        }
    }

    fn tree(children: Vec<Item>) -> Item {
        Item {
            id: "root".into(),
            label: "vrrl".into(),
            icon: None,
            platforms: Vec::new(),
            kind: ItemKind::Group { children },
        }
    }

    #[test]
    fn a_site_is_listed_by_any_website_on_it_at_any_depth() {
        let root = tree(vec![tree(vec![website("code", "https://github.com/dvrevb/vrrl")])]);
        assert!(is_listed(&root, &github()));
        assert!(is_listed(&root, &site_of("https://GitHub.com").expect("a site")));
    }

    #[test]
    fn a_site_no_website_is_on_isnt_listed() {
        let root = tree(vec![website("code", "https://github.com"), website("mail", "mailto:me@example.com")]);
        assert!(!is_listed(&root, &site_of("https://gith").expect("a site")));
        assert!(!is_listed(&root, &site_of("http://github.com").expect("a site")));
        assert!(!is_listed(&tree(Vec::new()), &github()));
    }

    #[test]
    fn recognises_images_by_their_first_bytes() {
        assert_eq!(image_type(PNG), Some("image/png"));
        assert_eq!(image_type(ICO), Some("image/x-icon"));
        assert_eq!(image_type(b"GIF89a..."), Some("image/gif"));
        assert_eq!(image_type(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(image_type(b"RIFF\x10\0\0\0WEBPVP8 "), Some("image/webp"));
    }

    #[test]
    fn refuses_pages_and_empty_icons() {
        assert_eq!(image_type(b"<!doctype html><html>"), None);
        assert_eq!(image_type(b"<svg xmlns='http://www.w3.org/2000/svg'/>"), None);
        assert_eq!(image_type(&[0, 0, 1, 0, 0, 0, 0]), None);
        assert_eq!(image_type(b""), None);
    }

    #[test]
    fn fetches_an_icon_and_keeps_it() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(PNG.to_vec())));
        let storage = FakeStorage::default();

        let found = look_up(&web, &storage, folder(), &github(), now());

        assert_eq!(found, Found::Icon(png_url()));
        let saved = storage.bytes(&folder().join("443_github.com")).expect("kept");
        assert_eq!(unpack(&saved), Some((now(), PNG.to_vec())));
    }

    #[test]
    fn uses_a_kept_icon_without_asking_the_site() {
        let web = FakeWeb::default();
        let storage = kept(PNG, 29 * DAY);

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Icon(png_url()));
        assert!(lock(&web.asked).is_empty());
    }

    #[test]
    fn asks_again_once_a_kept_icon_is_a_month_old() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(ICO.to_vec())));
        let storage = kept(PNG, 30 * DAY);

        let found = look_up(&web, &storage, folder(), &github(), now());

        assert_eq!(found, Found::Icon(format!("data:image/x-icon;base64,{}", STANDARD.encode(ICO))));
        let saved = storage.bytes(&folder().join("443_github.com")).expect("kept");
        assert_eq!(unpack(&saved), Some((now(), ICO.to_vec())));
    }

    #[test]
    fn asks_again_when_a_kept_icon_is_dated_in_the_future() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(PNG.to_vec())));
        let storage = FakeStorage::default();
        let path = folder().join("443_github.com");
        lock(&storage.files).insert(path, pack(now() + DAY, ICO));

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Icon(png_url()));
        assert_eq!(lock(&web.asked).len(), 1);
    }

    #[test]
    fn keeps_using_an_old_icon_while_the_site_is_unreachable() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Err("The operation timed out".into()));
        let storage = kept(PNG, 40 * DAY);

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Icon(png_url()));
    }

    #[test]
    fn keeps_using_an_old_icon_when_the_site_drops_it() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(None));
        let storage = kept(PNG, 40 * DAY);

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Icon(png_url()));
    }

    #[test]
    fn an_unreachable_site_without_a_kept_icon_is_worth_asking_again() {
        let web = FakeWeb::default();
        let storage = FakeStorage::default();

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Unreachable);
        assert!(lock(&storage.files).is_empty());
    }

    #[test]
    fn a_site_without_an_icon_has_nothing() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(None));
        let storage = FakeStorage::default();

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Nothing);
    }

    #[test]
    fn a_page_where_the_icon_should_be_is_not_kept() {
        let page = b"<!doctype html><title>Not found</title>".to_vec();
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(page)));
        let storage = FakeStorage::default();

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Nothing);
        assert!(lock(&storage.files).is_empty());
    }

    #[test]
    fn an_icon_over_the_limit_is_refused() {
        let mut huge = PNG.to_vec();
        huge.resize(LIMIT + 1, 0);
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(huge)));
        let storage = FakeStorage::default();

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Nothing);
    }

    #[test]
    fn shows_the_icon_even_when_it_cant_be_kept() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(PNG.to_vec())));
        let storage = FakeStorage::default();
        storage.fail_writes.store(true, std::sync::atomic::Ordering::Relaxed);

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Icon(png_url()));
    }

    #[test]
    fn a_damaged_kept_file_is_fetched_again() {
        let web = FakeWeb::answering("https://github.com/favicon.ico", Ok(Some(PNG.to_vec())));
        let storage = FakeStorage::default();
        lock(&storage.files).insert(folder().join("443_github.com"), vec![1, 2, 3]);

        assert_eq!(look_up(&web, &storage, folder(), &github(), now()), Found::Icon(png_url()));
        assert_eq!(lock(&web.asked).len(), 1);
    }
}
