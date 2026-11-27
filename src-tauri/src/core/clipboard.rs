//! Telling whether the clipboard still holds what vrrl put there, so vrrl
//! never overwrites something the user copied in the meantime.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::platform::Clipboard;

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

fn hash(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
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
}
