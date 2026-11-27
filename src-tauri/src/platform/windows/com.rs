//! COM for the calling thread, which the shell APIs need.

use ::windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};

/// Initializes COM on this thread for as long as it lives, unless the thread
/// already set it up another way (then that stays as it is).
pub struct Com {
    initialized: bool,
}

impl Com {
    pub fn init() -> Self {
        // SAFETY: balanced by `CoUninitialize` in `drop` when it succeeded
        // (including S_FALSE, "already initialized").
        let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        Self {
            initialized: result.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: pairs with the successful `CoInitializeEx` above.
            unsafe { CoUninitialize() };
        }
    }
}
