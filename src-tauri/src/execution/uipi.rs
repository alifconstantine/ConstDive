/// Windows UIPI (User Interface Privilege Isolation) integrity level check
/// and protected OS process blocklist (adapted from agent-desktop).
pub const PROTECTED_OS_PROCESSES: &[&str] = &[
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "smss.exe",
    "lsaiso.exe",
    "dwm.exe",
    "explorer.exe",
];

pub fn is_protected_process(image_name: &str) -> bool {
    let lower = image_name.trim().to_ascii_lowercase();
    PROTECTED_OS_PROCESSES.iter().any(|p| *p == lower)
}

/// Checks whether the caller has sufficient integrity level (UIPI) to inject
/// physical input into `target_hwnd`. Fails closed if the target process runs
/// at a higher integrity level (e.g., Administrator / System).
pub fn check_uipi_allowed(target_hwnd: isize) -> Result<(), String> {
    if target_hwnd == 0 {
        return Ok(());
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        use windows_sys::Win32::Security::{
            GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation,
            TOKEN_MANDATORY_LABEL, TOKEN_QUERY, TokenIntegrityLevel,
        };
        use windows_sys::Win32::System::Threading::{
            GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

        unsafe fn token_integrity_rid(process_handle: HANDLE) -> Option<u32> {
            let mut token: HANDLE = std::ptr::null_mut();
            if unsafe { OpenProcessToken(process_handle, TOKEN_QUERY, &mut token) } == 0 {
                return None;
            }
            let mut needed: u32 = 0;
            unsafe {
                GetTokenInformation(token, TokenIntegrityLevel, std::ptr::null_mut(), 0, &mut needed);
            }
            if needed == 0 {
                unsafe { CloseHandle(token) };
                return None;
            }
            let mut buf = vec![0u8; needed as usize];
            let ok = unsafe {
                GetTokenInformation(
                    token,
                    TokenIntegrityLevel,
                    buf.as_mut_ptr() as *mut _,
                    needed,
                    &mut needed,
                )
            };
            unsafe { CloseHandle(token) };
            if ok == 0 {
                return None;
            }
            let label = unsafe { &*(buf.as_ptr() as *const TOKEN_MANDATORY_LABEL) };
            let sid = label.Label.Sid;
            if sid.is_null() {
                return None;
            }
            let count = unsafe { *GetSidSubAuthorityCount(sid) };
            if count == 0 {
                return None;
            }
            let rid = unsafe { *GetSidSubAuthority(sid, (count - 1) as u32) };
            Some(rid)
        }

        unsafe {
            let mut target_pid: u32 = 0;
            GetWindowThreadProcessId(target_hwnd as _, &mut target_pid);
            if target_pid == 0 {
                return Ok(());
            }

            let caller_rid = token_integrity_rid(GetCurrentProcess()).unwrap_or(0x2000); // Medium
            let target_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, target_pid);
            if target_proc.is_null() {
                // Access denied opening even limited query handle strongly implies elevated/protected target.
                return Err(
                    "UIPI blocked: target window belongs to an elevated or protected Windows process."
                        .into(),
                );
            }
            let target_rid = token_integrity_rid(target_proc);
            CloseHandle(target_proc);

            if let Some(t_rid) = target_rid {
                if t_rid > caller_rid {
                    return Err(format!(
                        "UIPI blocked: target process integrity (0x{t_rid:x}) exceeds ConstDive (0x{caller_rid:x})."
                    ));
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_critical_windows_processes() {
        assert!(is_protected_process("LSASS.EXE"));
        assert!(is_protected_process("explorer.exe"));
        assert!(is_protected_process("dwm.exe"));
        assert!(!is_protected_process("notepad.exe"));
    }
}
