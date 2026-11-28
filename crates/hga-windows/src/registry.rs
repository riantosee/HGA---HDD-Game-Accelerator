use std::ptr;

type Hkey = isize;

const HKEY_CURRENT_USER: Hkey = -2147483647isize; // 0x80000001
const HKEY_LOCAL_MACHINE: Hkey = -2147483646isize; // 0x80000002
const KEY_READ: u32 = 0x0002_0019;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(
        hkey: Hkey,
        lp_sub_key: *const u16,
        ul_options: u32,
        sam_desired: u32,
        phk_result: *mut Hkey,
    ) -> u32;
    fn RegQueryValueExW(
        hkey: Hkey,
        lp_value_name: *const u16,
        lp_reserved: *mut u32,
        lp_type: *mut u32,
        lp_data: *mut u8,
        lpcb_data: *mut u32,
    ) -> u32;
    fn RegCloseKey(hkey: Hkey) -> u32;
}

fn read_reg_string(root: Hkey, subkey: &str, value_name: &str) -> Option<String> {
    let sub_w: Vec<u16> = subkey.encode_utf16().chain(Some(0)).collect();
    let val_w: Vec<u16> = value_name.encode_utf16().chain(Some(0)).collect();
    let mut hkey: Hkey = 0;

    // SAFETY: Standard read-only Win32 registry query with null-terminated UTF-16 strings.
    let open_status = unsafe { RegOpenKeyExW(root, sub_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if open_status != 0 || hkey == 0 {
        return None;
    }

    let mut reg_type = 0u32;
    let mut byte_len = 0u32;
    let size_status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            ptr::null_mut(),
            &mut byte_len,
        )
    };
    if size_status != 0 || byte_len == 0 || (reg_type != REG_SZ && reg_type != REG_EXPAND_SZ) {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return None;
    }

    let mut buf = vec![0u8; byte_len as usize];
    let read_status = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr(),
            &mut byte_len,
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if read_status != 0 {
        return None;
    }

    let words: Vec<u16> = buf
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&w| w != 0)
        .collect();
    let s = String::from_utf16_lossy(&words).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s.replace('/', "\\"))
    }
}

/// Reads the installed Steam directory path from Windows Registry (HKCU / HKLM).
pub fn read_steam_install_path() -> Option<String> {
    read_reg_string(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")
        .or_else(|| {
            read_reg_string(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\WOW6432Node\Valve\Steam",
                "InstallPath",
            )
        })
        .or_else(|| read_reg_string(HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"))
}
