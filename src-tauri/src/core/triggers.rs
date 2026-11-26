//! State shared by every way of opening the wheel (hotkey, mouse hold, CLI).

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Default)]
pub struct TriggerState {
    paused: AtomicBool,
}

impl TriggerState {
    /// True while "Pause triggers" is checked in the tray. The CLI and the
    /// tray's own "Open wheel" still work; only hotkey and mouse hold stop.
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_unpaused_and_toggles() {
        let state = TriggerState::default();
        assert!(!state.is_paused());
        state.set_paused(true);
        assert!(state.is_paused());
        state.set_paused(false);
        assert!(!state.is_paused());
    }
}
