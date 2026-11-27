//! App icons from `.desktop` files, found in the hicolor theme or pixmaps.
//! Full icon-theme lookup (the user's theme, inheritance) waits for the
//! Linux bring-up.

use std::path::{Path, PathBuf};

use super::xdg;
use crate::platform::Icon;

/// Sizes to try, nearest to what a chamber shows first.
const SIZES: &[&str] = &["96x96", "128x128", "64x64", "256x256", "48x48", "512x512", "32x32"];
/// Icons bigger than this aren't icons.
const MAX_BYTES: u64 = 1 << 20;

pub fn icon(path: &str) -> Option<Icon> {
    if !path.ends_with(".desktop") {
        return None;
    }
    let entry = xdg::read_entry(&xdg::find_entry(path)?).ok()?;
    let name = entry.icon()?;
    let file = if Path::new(name).is_absolute() {
        PathBuf::from(name)
    } else {
        candidates(name, &xdg::data_dirs()).into_iter().find(|p| p.is_file())?
    };
    read(&file)
}

/// Where the icon called `name` may be, best first.
fn candidates(name: &str, data_dirs: &[PathBuf]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for dir in data_dirs {
        let hicolor = dir.join("icons/hicolor");
        paths.extend(SIZES.iter().map(|size| hicolor.join(size).join("apps").join(format!("{name}.png"))));
        paths.push(hicolor.join("scalable/apps").join(format!("{name}.svg")));
    }
    for ext in ["png", "svg"] {
        paths.push(PathBuf::from(format!("/usr/share/pixmaps/{name}.{ext}")));
    }
    paths
}

fn read(file: &Path) -> Option<Icon> {
    let mime = match file.extension()?.to_str()? {
        "png" => "image/png",
        "svg" => "image/svg+xml",
        _ => return None,
    };
    if file.metadata().ok()?.len() > MAX_BYTES {
        return None;
    }
    Some(Icon {
        mime,
        bytes: std::fs::read(file).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_in_hicolor_sizes_then_scalable_then_pixmaps() {
        let found = candidates("firefox", &[PathBuf::from("/usr/share")]);
        assert_eq!(found[0], PathBuf::from("/usr/share/icons/hicolor/96x96/apps/firefox.png"));
        assert_eq!(found[SIZES.len()], PathBuf::from("/usr/share/icons/hicolor/scalable/apps/firefox.svg"));
        assert_eq!(found.last(), Some(&PathBuf::from("/usr/share/pixmaps/firefox.svg")));
    }
}
