use std::alloc::{alloc, dealloc, Layout};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use hga_core::{HgaError, Result};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, SetFilePointerEx, FILE_BEGIN, FILE_FLAGS_AND_ATTRIBUTES,
    FILE_FLAG_NO_BUFFERING, FILE_FLAG_SEQUENTIAL_SCAN, FILE_GENERIC_READ, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END,
};

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Valid handle owned by this guard.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

/// RAII guard that lowers the current thread's CPU and I/O priority to Windows background mode.
pub struct BackgroundIoGuard {
    active: bool,
}

impl BackgroundIoGuard {
    pub fn enter() -> Self {
        // SAFETY: Setting background mode on current thread is a documented Win32 operation.
        let ok = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
        Self { active: ok.is_ok() }
    }
}

impl Drop for BackgroundIoGuard {
    fn drop(&mut self) {
        if self.active {
            // SAFETY: Restores thread priority paired with THREAD_MODE_BACKGROUND_BEGIN.
            unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END);
            }
        }
    }
}

/// Page/sector-aligned buffer required by Windows `FILE_FLAG_NO_BUFFERING`.
struct AlignedBuffer {
    ptr: *mut u8,
    layout: Layout,
}

impl AlignedBuffer {
    fn new(size: usize, align: usize) -> Result<Self> {
        let aligned_size = ((size.max(align) + align - 1) / align) * align;
        let layout = Layout::from_size_align(aligned_size, align)
            .map_err(|e| HgaError::Internal(format!("Invalid aligned layout: {e}")))?;
        // SAFETY: `aligned_size > 0` and alignment is a power of two.
        let ptr = unsafe { alloc(layout) };
        if ptr.is_null() {
            return Err(HgaError::Internal("Failed to allocate aligned read buffer".into()));
        }
        Ok(Self { ptr, layout })
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `ptr` is valid for `layout.size()` bytes for the lifetime of `self`.
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.layout.size()) }
    }
}

impl Drop for AlignedBuffer {
    fn drop(&mut self) {
        // SAFETY: `ptr` was allocated with `self.layout`.
        unsafe { dealloc(self.ptr, self.layout) };
    }
}

fn to_wide_null(path: &Path) -> Vec<u16> {
    OsStr::new(path).encode_wide().chain(Some(0)).collect()
}

/// Performs a controlled buffered sequential read (`FILE_FLAG_SEQUENTIAL_SCAN`) so Windows
/// populates the Standby List (System File Cache) without locking RAM or modifying game files.
///
/// Calls `on_chunk(chunk_bytes)` after each chunk, allowing callers to throttle or observe progress.
/// Returns total bytes read, or `HgaError::Cancelled` if `cancel` becomes true.
pub fn read_file_sequential_cached<F>(
    path: &Path,
    offset: u64,
    max_bytes: Option<u64>,
    chunk_size: usize,
    cancel: &AtomicBool,
    mut on_chunk: F,
) -> Result<u64>
where
    F: FnMut(u64) -> Result<()>,
{
    let wide = to_wide_null(path);
    // SAFETY: Read-only shared handle; never writes or blocks game access.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_SEQUENTIAL_SCAN,
            None,
        )
    }
    .map_err(|e| HgaError::WindowsApi {
        api: "CreateFileW(sequential)",
        message: format!("{}: {e}", path.display()),
    })?;
    let _guard = OwnedHandle(handle);

    if offset > 0 {
        // SAFETY: Seeking within opened read handle.
        unsafe {
            SetFilePointerEx(handle, offset as i64, None, FILE_BEGIN).map_err(|e| {
                HgaError::WindowsApi {
                    api: "SetFilePointerEx",
                    message: e.to_string(),
                }
            })?;
        }
    }

    let buf_size = chunk_size.clamp(64 * 1024, 4 * 1024 * 1024);
    let mut buffer = vec![0u8; buf_size];
    let mut total_read = 0u64;

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(HgaError::Cancelled("Preload read cancelled".into()));
        }

        let to_read = match max_bytes {
            Some(limit) => {
                let remaining = limit.saturating_sub(total_read);
                if remaining == 0 {
                    break;
                }
                (remaining as usize).min(buffer.len())
            }
            None => buffer.len(),
        };

        let mut bytes_read = 0u32;
        // SAFETY: Reading into valid mutable slice of `buffer`.
        unsafe {
            ReadFile(
                handle,
                Some(&mut buffer[..to_read]),
                Some(&mut bytes_read),
                None,
            )
            .map_err(|e| HgaError::WindowsApi {
                api: "ReadFile(sequential)",
                message: e.to_string(),
            })?;
        }

        if bytes_read == 0 {
            break;
        }

        total_read += bytes_read as u64;
        on_chunk(bytes_read as u64)?;
    }

    Ok(total_read)
}

/// Performs an unbuffered direct-from-disk sequential read (`FILE_FLAG_NO_BUFFERING`)
/// bypassing the Windows file cache — used strictly for honest Cold Baseline microbenchmarks.
pub fn read_file_unbuffered_cold(
    path: &Path,
    max_bytes: Option<u64>,
    chunk_size: usize,
    cancel: &AtomicBool,
) -> Result<u64> {
    const ALIGN: usize = 4096;
    let wide = to_wide_null(path);
    let flags = FILE_FLAGS_AND_ATTRIBUTES(FILE_FLAG_NO_BUFFERING.0 | FILE_FLAG_SEQUENTIAL_SCAN.0);

    // SAFETY: Read-only shared handle bypassing OS cache.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            FILE_GENERIC_READ.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            flags,
            None,
        )
    }
    .map_err(|e| HgaError::WindowsApi {
        api: "CreateFileW(unbuffered)",
        message: format!("{}: {e}", path.display()),
    })?;
    let _guard = OwnedHandle(handle);

    let aligned_chunk = ((chunk_size.clamp(64 * 1024, 4 * 1024 * 1024) + ALIGN - 1) / ALIGN) * ALIGN;
    let mut aligned_buf = AlignedBuffer::new(aligned_chunk, ALIGN)?;
    let slice = aligned_buf.as_mut_slice();
    let mut total_read = 0u64;

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(HgaError::Cancelled("Unbuffered benchmark cancelled".into()));
        }

        let to_read = match max_bytes {
            Some(limit) => {
                let remaining = limit.saturating_sub(total_read);
                if remaining == 0 {
                    break;
                }
                // FILE_FLAG_NO_BUFFERING requires read length to be a multiple of sector size (4096).
                let rounded = (((remaining as usize) + ALIGN - 1) / ALIGN) * ALIGN;
                rounded.min(slice.len())
            }
            None => slice.len(),
        };

        let mut bytes_read = 0u32;
        // SAFETY: `slice` is 4096-byte aligned and `to_read` is a multiple of 4096 bytes.
        unsafe {
            ReadFile(
                handle,
                Some(&mut slice[..to_read]),
                Some(&mut bytes_read),
                None,
            )
            .map_err(|e| HgaError::WindowsApi {
                api: "ReadFile(unbuffered)",
                message: e.to_string(),
            })?;
        }

        if bytes_read == 0 {
            break;
        }
        total_read += bytes_read as u64;
    }

    Ok(total_read)
}
