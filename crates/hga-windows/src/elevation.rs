use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{
    GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

struct HandleGuard(HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Handle was returned by a Win32 API and owned by this guard.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// Returns true if the current process is running with elevated (Administrator) privileges.
pub fn is_process_elevated() -> bool {
    let mut token = HANDLE::default();
    // SAFETY: Querying our own process token with read-only TOKEN_QUERY access.
    let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
    if opened.is_err() {
        return false;
    }
    let _guard = HandleGuard(token);

    let mut elevation = TOKEN_ELEVATION::default();
    let mut ret_len = 0u32;
    // SAFETY: Buffer points to valid TOKEN_ELEVATION of exact size.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
    };
    ok.is_ok() && elevation.TokenIsElevated != 0
}
