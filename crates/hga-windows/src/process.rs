use hga_core::{HgaError, Result};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, GetProcessIoCounters, OpenProcess, QueryFullProcessImageNameW,
    IO_COUNTERS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Handle owned exclusively by this guard.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProcessEntry {
    pub pid: u32,
    pub parent_pid: u32,
    pub exe_name: String,
    pub exe_path: Option<String>,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessTelemetry {
    pub read_ops: u64,
    pub read_bytes: u64,
    pub write_ops: u64,
    pub write_bytes: u64,
    pub working_set_bytes: u64,
}

fn wide_slice_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

pub fn query_process_image_path(pid: u32) -> Option<String> {
    // SAFETY: Read-only limited info query.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let _guard = OwnedHandle(handle);

    let mut buf = vec![0u16; 1024];
    let mut size = buf.len() as u32;
    // SAFETY: Valid process handle and UTF-16 output buffer.
    let ok = unsafe {
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut size,
        )
    };
    if ok.is_ok() && size > 0 {
        Some(String::from_utf16_lossy(&buf[..size as usize]))
    } else {
        None
    }
}

pub fn list_running_processes() -> Result<Vec<ProcessEntry>> {
    // SAFETY: Creating a process snapshot is standard Win32 user-mode API.
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.map_err(|e| {
        HgaError::WindowsApi {
            api: "CreateToolhelp32Snapshot",
            message: e.to_string(),
        }
    })?;
    let _guard = OwnedHandle(snap);

    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    let mut result = Vec::new();
    // SAFETY: `dwSize` is initialized to exact size of PROCESSENTRY32W.
    let mut has_row = unsafe { Process32FirstW(snap, &mut entry) }.is_ok();
    while has_row {
        let pid = entry.th32ProcessID;
        let exe_name = wide_slice_to_string(&entry.szExeFile);
        result.push(ProcessEntry {
            pid,
            parent_pid: entry.th32ParentProcessID,
            exe_name,
            exe_path: None,
        });
        // SAFETY: Valid snapshot handle and initialized entry.
        has_row = unsafe { Process32NextW(snap, &mut entry) }.is_ok();
    }

    Ok(result)
}

pub fn query_process_telemetry(pid: u32) -> Option<ProcessTelemetry> {
    // SAFETY: Limited read-only query works for standard-user processes.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
    let _guard = OwnedHandle(handle);

    let mut io = IO_COUNTERS::default();
    let mut mem = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };

    // SAFETY: Valid pointers and initialized cb size.
    let io_ok = unsafe { GetProcessIoCounters(handle, &mut io) }.is_ok();
    // SAFETY: Valid pointers and initialized cb size.
    let mem_ok = unsafe {
        K32GetProcessMemoryInfo(
            handle,
            &mut mem,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .as_bool()
    };

    if !io_ok && !mem_ok {
        return None;
    }

    Some(ProcessTelemetry {
        read_ops: if io_ok { io.ReadOperationCount } else { 0 },
        read_bytes: if io_ok { io.ReadTransferCount } else { 0 },
        write_ops: if io_ok { io.WriteOperationCount } else { 0 },
        write_bytes: if io_ok { io.WriteTransferCount } else { 0 },
        working_set_bytes: if mem_ok { mem.WorkingSetSize as u64 } else { 0 },
    })
}

pub fn is_process_alive(pid: u32) -> bool {
    let Ok(handle) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return false;
    };
    let _guard = OwnedHandle(handle);

    let mut exit_code = 0u32;
    // SAFETY: Valid handle and output pointer.
    let ok = unsafe { GetExitCodeProcess(handle, &mut exit_code) };
    ok.is_ok() && exit_code == STILL_ACTIVE.0 as u32
}
