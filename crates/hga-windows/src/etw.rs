use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hga_core::{HgaError, Result};

use crate::elevation::is_process_elevated;

/// Observed file read summary from an elevated Windows ETW kernel file session.
#[derive(Debug, Clone)]
pub struct EtwFileObservation {
    pub file_path: String,
    pub first_offset: u64,
    pub total_bytes_read: u64,
    pub read_events: u32,
    pub first_seen_ms: u64,
}

// Documented Win32 ETW constants (evntrace.h / evntcons.h)
const WNODE_FLAG_TRACED_GUID: u32 = 0x0002_0000;
const EVENT_TRACE_REAL_TIME_MODE: u32 = 0x0000_0100;
const EVENT_TRACE_CONTROL_STOP: u32 = 1;
const PROCESS_TRACE_MODE_REAL_TIME: u32 = 0x0000_0100;
const PROCESS_TRACE_MODE_EVENT_RECORD: u32 = 0x1000_0000;
const EVENT_CONTROL_CODE_ENABLE_PROVIDER: u32 = 1;
const TRACE_LEVEL_INFORMATION: u8 = 4;
const INVALID_PROCESSTRACE_HANDLE: u64 = u64::MAX;

// Microsoft-Windows-Kernel-File {EDD08927-9856-4E65-B057-0E0E531A93FA}
const KERNEL_FILE_PROVIDER: Guid = Guid {
    data1: 0xEDD0_8927,
    data2: 0x9856,
    data3: 0x4E65,
    data4: [0xB0, 0x57, 0x0E, 0x0E, 0x53, 0x1A, 0x93, 0xFA],
};
// KERNEL_FILE_KEYWORD_FILENAME (0x10) | KERNEL_FILE_KEYWORD_CREATE (0x80) | KERNEL_FILE_KEYWORD_READ (0x100)
const KERNEL_FILE_KEYWORDS: u64 = 0x0000_0000_0000_0190;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct WnodeHeader {
    buffer_size: u32,
    provider_id: u32,
    historical_context: u64,
    timestamp: i64,
    guid: Guid,
    client_context: u32,
    flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EventTraceProperties {
    wnode: WnodeHeader,
    buffer_size: u32,
    minimum_buffers: u32,
    maximum_buffers: u32,
    maximum_file_size: u32,
    log_file_mode: u32,
    flush_timer: u32,
    enable_flags: u32,
    age_limit: i32,
    number_of_buffers: u32,
    free_buffers: u32,
    events_lost: u32,
    buffers_written: u32,
    log_buffers_lost: u32,
    real_time_buffers_lost: u32,
    logger_thread_id: isize,
    log_file_name_offset: u32,
    logger_name_offset: u32,
}

#[repr(C)]
struct EventTracePropertiesBuf {
    props: EventTraceProperties,
    session_name: [u16; 128],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EventDescriptor {
    id: u16,
    version: u8,
    channel: u8,
    level: u8,
    opcode: u8,
    task: u16,
    keyword: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct EventHeader {
    size: u16,
    header_type: u16,
    flags: u16,
    event_property: u16,
    thread_id: u32,
    process_id: u32,
    timestamp: i64,
    provider_id: Guid,
    event_descriptor: EventDescriptor,
    kernel_time: u32,
    user_time: u32,
    activity_id: Guid,
}

#[repr(C)]
struct EventRecord {
    event_header: EventHeader,
    buffer_context: [u8; 8],
    extended_data_count: u16,
    user_data_length: u16,
    extended_data: *mut core::ffi::c_void,
    user_data: *const u8,
    user_context: *mut core::ffi::c_void,
}

#[repr(C)]
struct EventTraceLogfileW {
    log_file_name: *mut u16,
    logger_name: *mut u16,
    current_time: i64,
    buffers_read: u32,
    process_trace_mode: u32,
    current_event: [u8; 88],
    logfile_header: [u8; 280],
    buffer_callback: Option<unsafe extern "system" fn(*mut core::ffi::c_void) -> u32>,
    buffer_size: u32,
    filled: u32,
    events_lost: u32,
    event_record_callback: Option<unsafe extern "system" fn(*mut EventRecord)>,
    is_kernel_trace: u32,
    context: *mut core::ffi::c_void,
}

#[link(name = "advapi32")]
extern "system" {
    fn StartTraceW(
        trace_handle: *mut u64,
        instance_name: *const u16,
        properties: *mut EventTraceProperties,
    ) -> u32;
    fn EnableTraceEx2(
        trace_handle: u64,
        provider_id: *const Guid,
        control_code: u32,
        level: u8,
        match_any_keyword: u64,
        match_all_keyword: u64,
        timeout: u32,
        enable_parameters: *const core::ffi::c_void,
    ) -> u32;
    fn ControlTraceW(
        trace_handle: u64,
        instance_name: *const u16,
        properties: *mut EventTraceProperties,
        control_code: u32,
    ) -> u32;
    fn OpenTraceW(logfile: *mut EventTraceLogfileW) -> u64;
    fn ProcessTrace(
        handle_array: *const u64,
        handle_count: u32,
        start_time: *const core::ffi::c_void,
        end_time: *const core::ffi::c_void,
    ) -> u32;
    fn CloseTrace(trace_handle: u64) -> u32;
}

struct CaptureContext {
    install_dir_lower: String,
    target_pid: Option<u32>,
    started: Instant,
    file_object_map: HashMap<u64, String>,
    observations: HashMap<String, EtwFileObservation>,
}

static ETW_CAPTURE_LOCK: Mutex<()> = Mutex::new(());

fn extract_utf16_path(bytes: &[u8]) -> Option<String> {
    if bytes.len() < 6 {
        return None;
    }
    let words: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&w| w != 0)
        .collect();
    if words.is_empty() {
        return None;
    }
    Some(String::from_utf16_lossy(&words))
}

/// Converts NT device path (`\Device\HarddiskVolume2\GAME\...`) suffix match against install_dir.
fn resolve_path_under_install_dir(raw: &str, install_dir_lower: &str) -> Option<String> {
    let raw_lower = raw.to_ascii_lowercase();
    // Strip drive letter prefix from install_dir (e.g. `d:\game\foo` -> `\game\foo`)
    let rel_dir = if install_dir_lower.len() >= 2 && install_dir_lower.as_bytes()[1] == b':' {
        &install_dir_lower[2..]
    } else {
        install_dir_lower
    };
    let pos = raw_lower.find(rel_dir)?;
    let suffix = &raw[pos + rel_dir.len()..];
    let base = install_dir_lower.trim_end_matches('\\');
    Some(format!("{base}{suffix}"))
}

unsafe extern "system" fn etw_event_callback(record: *mut EventRecord) {
    if record.is_null() {
        return;
    }
    let rec = &*record;
    if rec.user_context.is_null() || rec.user_data.is_null() || rec.user_data_length < 16 {
        return;
    }
    let ctx = &mut *(rec.user_context as *mut CaptureContext);
    if let Some(pid) = ctx.target_pid {
        if rec.event_header.process_id != pid && rec.event_header.event_descriptor.id != 10 {
            return;
        }
    }

    let data = std::slice::from_raw_parts(rec.user_data, rec.user_data_length as usize);
    let event_id = rec.event_header.event_descriptor.id;

    match event_id {
        // NameCreate / FileCreate (Event ID 10 / 12): FileObject (8B) + ... + UTF-16 FileName
        10 | 12 => {
            if data.len() >= 16 {
                let file_obj = u64::from_le_bytes(data[0..8].try_into().unwrap_or([0; 8]));
                let name_offset = if event_id == 10 { 8 } else { 32 };
                if data.len() > name_offset {
                    if let Some(raw_name) = extract_utf16_path(&data[name_offset..]) {
                        if let Some(matched) =
                            resolve_path_under_install_dir(&raw_name, &ctx.install_dir_lower)
                        {
                            ctx.file_object_map.insert(file_obj, matched);
                        }
                    }
                }
            }
        }
        // Read (Event ID 15): ByteOffset (8B) + IrpPtr (8B) + FileObject (8B) + FileKey (8B) + ThreadId (4B) + IoSize (4B)
        15 => {
            if data.len() >= 40 {
                let offset = u64::from_le_bytes(data[0..8].try_into().unwrap_or([0; 8]));
                let file_obj = u64::from_le_bytes(data[16..24].try_into().unwrap_or([0; 8]));
                let io_size = u32::from_le_bytes(data[36..40].try_into().unwrap_or([0; 4])) as u64;
                if let Some(path) = ctx.file_object_map.get(&file_obj).cloned() {
                    let elapsed_ms = ctx.started.elapsed().as_millis() as u64;
                    let entry = ctx
                        .observations
                        .entry(path.clone())
                        .or_insert_with(|| EtwFileObservation {
                            file_path: path,
                            first_offset: offset,
                            total_bytes_read: 0,
                            read_events: 0,
                            first_seen_ms: elapsed_ms,
                        });
                    entry.first_offset = entry.first_offset.min(offset);
                    entry.total_bytes_read = entry.total_bytes_read.saturating_add(io_size);
                    entry.read_events = entry.read_events.saturating_add(1);
                }
            }
        }
        _ => {}
    }
}

fn build_properties(session_name: &str) -> EventTracePropertiesBuf {
    let mut buf = EventTracePropertiesBuf {
        props: EventTraceProperties {
            wnode: WnodeHeader {
                buffer_size: std::mem::size_of::<EventTracePropertiesBuf>() as u32,
                provider_id: 0,
                historical_context: 0,
                timestamp: 0,
                guid: Guid::default(),
                client_context: 1, // QPC clock
                flags: WNODE_FLAG_TRACED_GUID,
            },
            buffer_size: 64,
            minimum_buffers: 4,
            maximum_buffers: 16,
            maximum_file_size: 0,
            log_file_mode: EVENT_TRACE_REAL_TIME_MODE,
            flush_timer: 1,
            enable_flags: 0,
            age_limit: 0,
            number_of_buffers: 0,
            free_buffers: 0,
            events_lost: 0,
            buffers_written: 0,
            log_buffers_lost: 0,
            real_time_buffers_lost: 0,
            logger_thread_id: 0,
            log_file_name_offset: 0,
            logger_name_offset: std::mem::size_of::<EventTraceProperties>() as u32,
        },
        session_name: [0u16; 128],
    };
    for (i, w) in session_name.encode_utf16().take(127).enumerate() {
        buf.session_name[i] = w;
    }
    buf
}

/// Captures real Windows Kernel File I/O ETW events scoped strictly to `install_dir`.
///
/// Requires Administrator elevation (`is_process_elevated() == true`); returns
/// `HgaError::ElevationRequired` cleanly in standard-user mode.
pub fn capture_etw_file_reads(
    install_dir: &Path,
    target_pid: Option<u32>,
    duration: Duration,
) -> Result<Vec<EtwFileObservation>> {
    if !is_process_elevated() {
        return Err(HgaError::ElevationRequired(
            "ETW kernel file profiling requires running HGA as Administrator; standard-user Tier-1 profiling remains available.".into(),
        ));
    }

    let _guard = ETW_CAPTURE_LOCK
        .lock()
        .map_err(|_| HgaError::Internal("ETW capture lock poisoned".into()))?;

    let session_name = "HGA_FileProfile_Session";
    let mut name_wide: Vec<u16> = session_name.encode_utf16().chain(Some(0)).collect();

    // Stop any stale session from an interrupted previous run.
    let mut stop_props = build_properties(session_name);
    unsafe {
        let _ = ControlTraceW(0, name_wide.as_ptr(), &mut stop_props.props, EVENT_TRACE_CONTROL_STOP);
    }

    let mut start_props = build_properties(session_name);
    let mut session_handle: u64 = 0;
    let status = unsafe { StartTraceW(&mut session_handle, name_wide.as_ptr(), &mut start_props.props) };
    if status != 0 {
        return Err(HgaError::WindowsApi {
            api: "StartTraceW",
            message: format!("Win32 error code {status}"),
        });
    }

    let enable_status = unsafe {
        EnableTraceEx2(
            session_handle,
            &KERNEL_FILE_PROVIDER,
            EVENT_CONTROL_CODE_ENABLE_PROVIDER,
            TRACE_LEVEL_INFORMATION,
            KERNEL_FILE_KEYWORDS,
            0,
            0,
            std::ptr::null(),
        )
    };
    if enable_status != 0 {
        let mut cleanup = build_properties(session_name);
        unsafe {
            let _ = ControlTraceW(session_handle, name_wide.as_ptr(), &mut cleanup.props, EVENT_TRACE_CONTROL_STOP);
        }
        return Err(HgaError::WindowsApi {
            api: "EnableTraceEx2",
            message: format!("Win32 error code {enable_status}"),
        });
    }

    let mut ctx = Box::new(CaptureContext {
        install_dir_lower: install_dir.to_string_lossy().to_ascii_lowercase(),
        target_pid,
        started: Instant::now(),
        file_object_map: HashMap::new(),
        observations: HashMap::new(),
    });

    let mut logfile: EventTraceLogfileW = unsafe { std::mem::zeroed() };
    logfile.logger_name = name_wide.as_mut_ptr();
    logfile.process_trace_mode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
    logfile.event_record_callback = Some(etw_event_callback);
    logfile.context = (&mut *ctx as *mut CaptureContext).cast();

    let trace_handle = unsafe { OpenTraceW(&mut logfile) };
    if trace_handle == INVALID_PROCESSTRACE_HANDLE {
        let mut cleanup = build_properties(session_name);
        unsafe {
            let _ = ControlTraceW(session_handle, name_wide.as_ptr(), &mut cleanup.props, EVENT_TRACE_CONTROL_STOP);
        }
        return Err(HgaError::WindowsApi {
            api: "OpenTraceW",
            message: "Failed to open real-time ETW consumer handle".into(),
        });
    }

    // Stop the session after `duration` on a background stopper thread so ProcessTrace returns cleanly.
    let stop_after = duration.clamp(Duration::from_secs(3), Duration::from_secs(60));
    let stopper_name = session_name.to_string();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(stop_after);
        let wide: Vec<u16> = stopper_name.encode_utf16().chain(Some(0)).collect();
        let mut props = build_properties(&stopper_name);
        unsafe {
            let _ = ControlTraceW(session_handle, wide.as_ptr(), &mut props.props, EVENT_TRACE_CONTROL_STOP);
        }
    });

    unsafe {
        let _ = ProcessTrace(&trace_handle, 1, std::ptr::null(), std::ptr::null());
        let _ = CloseTrace(trace_handle);
    }
    let _ = stopper.join();

    let mut list: Vec<EtwFileObservation> = ctx.observations.into_values().collect();
    list.sort_by_key(|o| o.first_seen_ms);
    Ok(list)
}
