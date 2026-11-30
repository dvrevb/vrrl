//! Running what the wheel picked, and the icons it shows for apps and
//! websites.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::SystemTime;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tauri::{AppHandle, Manager};

use crate::core::config::ConfigState;
use crate::core::executor::{self, Outcome, Runner};
use crate::core::model::Item;
use crate::core::site_icon::{self, Found};
use crate::platform::{Platform, lock};

/// Run `item` on a thread of its own: launching can take a moment, and a
/// paste waits for focus to settle. Failures become notifications, since the
/// wheel has closed by then.
pub fn run_in_background(app: &AppHandle, item: Item, restore_clipboard: bool) {
    let app = app.clone();
    std::thread::spawn(move || run(&app, &item, restore_clipboard));
}

fn run(app: &AppHandle, item: &Item, restore_clipboard: bool) {
    let platform = app.state::<Platform>();
    let home = app.path().home_dir().ok();
    let runner = Runner {
        launcher: &*platform.launcher,
        system: &*platform.system,
        clipboard: &*platform.clipboard,
        input: &*platform.input,
        system_actions: platform.system_actions,
        home: home.as_deref(),
        restore_clipboard,
        wait: &std::thread::sleep,
    };
    log::info!("Running {} \"{}\" ({})", item.kind_name(), item.label, item.id);
    match runner.run(item) {
        Ok(Outcome::Done) => {}
        Ok(Outcome::Copied) => notify(
            app,
            &format!("Copied {}", item.label.trim()),
            &format!("Press {} to paste it.", platform.paste_key),
        ),
        Err(e) => {
            log::warn!("Couldn't run {} \"{}\": {e:#}", item.kind_name(), item.label);
            notify(app, &executor::failure_title(item), &format!("{e:#}"));
        }
    }
}

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.state::<Platform>().notifier.notify(app, title, body) {
        log::warn!("Couldn't show a notification ({title}: {body}): {e:#}");
    }
}

/// App icons as `data:` URLs, kept for as long as vrrl runs. `None` is kept
/// too, so an app without an icon isn't asked about again.
#[derive(Default)]
pub struct IconCache(Mutex<HashMap<String, Option<String>>>);

/// The icon for the app or file at `path` (as an item stores it), as a
/// `data:` URL the webview can show.
pub fn icon_url(app: &AppHandle, path: &str) -> Option<String> {
    let path = executor::expand_home(path, app.path().home_dir().ok().as_deref());
    if path.is_empty() {
        return None;
    }
    let cache = app.state::<IconCache>();
    if let Some(known) = lock(&cache.0).get(&path) {
        return known.clone();
    }
    let url = match app.state::<Platform>().launcher.icon(&path) {
        Ok(icon) => icon.map(|i| format!("data:{};base64,{}", i.mime, STANDARD.encode(&i.bytes))),
        Err(e) => {
            log::debug!("No icon for {path}: {e:#}");
            None
        }
    };
    lock(&cache.0).insert(path, url.clone());
    url
}

/// Websites' icons as `data:` URLs, by site, kept for as long as vrrl runs.
/// A site that couldn't be reached isn't kept, so it's asked again later.
#[derive(Default)]
pub struct SiteIconCache(Mutex<HashMap<String, Option<String>>>);

/// The icon of the website at `address`, as a `data:` URL the webview can
/// show. `None` when Settings turned site icons off, or no saved website
/// is on that site: then no site is asked.
pub fn site_icon_url(app: &AppHandle, address: &str) -> Option<String> {
    let site = site_icon::site_of(address)?;
    let config = app.state::<ConfigState>().config();
    if !config.settings.site_icons || !site_icon::is_listed(&config.root, &site) {
        return None;
    }
    let cache = app.state::<SiteIconCache>();
    if let Some(known) = lock(&cache.0).get(&site.origin) {
        return known.clone();
    }
    let folder = match app.path().app_cache_dir() {
        Ok(dir) => dir.join(site_icon::FOLDER),
        Err(e) => {
            log::warn!("No cache folder for site icons: {e}");
            return None;
        }
    };
    let platform = app.state::<Platform>();
    let url = match site_icon::look_up(&*platform.web, &*platform.storage, &folder, &site, SystemTime::now()) {
        Found::Icon(url) => Some(url),
        Found::Nothing => None,
        Found::Unreachable => return None,
    };
    lock(&cache.0).insert(site.origin, url.clone());
    url
}
