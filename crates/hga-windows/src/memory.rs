use hga_core::{HgaError, Result};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Debug, Clone, Copy)]
pub struct RawMemoryInfo {
    pub total_phys_bytes: u64,
    pub avail_phys_bytes: u64,
    pub memory_load_pct: u32,
}

pub fn query_memory_status() -> Result<RawMemoryInfo> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };

    // SAFETY: `mem` has `dwLength` initialized to its exact struct size as required by Win32.
    unsafe {
        GlobalMemoryStatusEx(&mut mem).map_err(|e| HgaError::WindowsApi {
            api: "GlobalMemoryStatusEx",
            message: e.to_string(),
        })?;
    }

    Ok(RawMemoryInfo {
        total_phys_bytes: mem.ullTotalPhys,
        avail_phys_bytes: mem.ullAvailPhys,
        memory_load_pct: mem.dwMemoryLoad,
    })
}
