use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use hga_core::{DiskBusyState, DiskMetrics, HgaError, Result};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhExpandWildCardPathW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE,
};

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

struct DiskCounterSet {
    instance_name: String,
    physical_disk_number: Option<u32>,
    disk_time: Option<isize>,
    queue_len: Option<isize>,
    read_bps: Option<isize>,
    write_bps: Option<isize>,
    avg_read_sec: Option<isize>,
}

/// Real Windows PDH PhysicalDisk performance counter collector.
pub struct DiskPdhMonitor {
    query: isize,
    counters: Vec<DiskCounterSet>,
}

// SAFETY: PDH handles are accessed strictly behind a Mutex in `hga-monitor`.
unsafe impl Send for DiskPdhMonitor {}

impl Drop for DiskPdhMonitor {
    fn drop(&mut self) {
        if self.query != 0 {
            // SAFETY: Query handle was opened by PdhOpenQueryW and owned by this struct.
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

fn parse_disk_number(instance: &str) -> Option<u32> {
    if instance.eq_ignore_ascii_case("_Total") {
        return None;
    }
    instance
        .split_whitespace()
        .next()
        .and_then(|first| first.parse::<u32>().ok())
}

fn extract_instance_from_path(counter_path: &str) -> Option<String> {
    let open = counter_path.find('(')?;
    let close = counter_path[open + 1..].find(')')?;
    Some(counter_path[open + 1..open + 1 + close].to_string())
}

fn expand_physical_disk_instances() -> Vec<String> {
    let wildcard = to_wide_null(r"\PhysicalDisk(*)\% Disk Time");
    let mut buf_len = 0u32;

    // First call gets required buffer size (returns PDH_MORE_DATA).
    // SAFETY: Querying required buffer length for PDH wildcard expansion.
    unsafe {
        let _ = PdhExpandWildCardPathW(
            PCWSTR::null(),
            PCWSTR(wildcard.as_ptr()),
            PWSTR::null(),
            &mut buf_len,
            0,
        );
    }

    if buf_len == 0 {
        return vec!["_Total".to_string()];
    }

    let mut buf = vec![0u16; buf_len as usize + 2];
    // SAFETY: Buffer sized according to PDH's reported `buf_len`.
    let status = unsafe {
        PdhExpandWildCardPathW(
            PCWSTR::null(),
            PCWSTR(wildcard.as_ptr()),
            PWSTR(buf.as_mut_ptr()),
            &mut buf_len,
            0,
        )
    };
    if status != 0 {
        return vec!["_Total".to_string()];
    }

    let mut instances = Vec::new();
    let mut start = 0usize;
    while start < buf.len() {
        let Some(rel_end) = buf[start..].iter().position(|&c| c == 0) else {
            break;
        };
        if rel_end == 0 {
            break;
        }
        let path = String::from_utf16_lossy(&buf[start..start + rel_end]);
        start += rel_end + 1;
        if let Some(inst) = extract_instance_from_path(&path) {
            if !instances.contains(&inst) {
                instances.push(inst);
            }
        }
    }

    if !instances.iter().any(|i| i.eq_ignore_ascii_case("_Total")) {
        instances.push("_Total".to_string());
    }
    instances
}

fn add_counter(query: isize, path: &str) -> Option<isize> {
    let wide = to_wide_null(path);
    let mut counter: isize = 0;
    // SAFETY: Valid PDH query handle and null-terminated English counter path.
    let status = unsafe { PdhAddEnglishCounterW(query, PCWSTR(wide.as_ptr()), 0, &mut counter) };
    if status == 0 {
        Some(counter)
    } else {
        None
    }
}

fn read_double(counter: Option<isize>) -> f64 {
    let Some(c) = counter else {
        return 0.0;
    };
    let mut val = PDH_FMT_COUNTERVALUE::default();
    // SAFETY: Reading double formatted counter value from valid PDH counter handle.
    let status = unsafe { PdhGetFormattedCounterValue(c, PDH_FMT_DOUBLE, None, &mut val) };
    if status == 0 {
        // SAFETY: Union field `doubleValue` is active because PDH_FMT_DOUBLE succeeded.
        let v = unsafe { val.Anonymous.doubleValue };
        if v.is_finite() && v >= 0.0 {
            v
        } else {
            0.0
        }
    } else {
        0.0
    }
}

impl DiskPdhMonitor {
    pub fn new() -> Result<Self> {
        let mut query: isize = 0;
        // SAFETY: Opening a new local PDH query.
        let status = unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        if status != 0 {
            return Err(HgaError::WindowsApi {
                api: "PdhOpenQueryW",
                message: format!("PDH status code 0x{status:08X}"),
            });
        }

        let instances = expand_physical_disk_instances();
        let mut counters = Vec::with_capacity(instances.len());
        for inst in instances {
            let physical_disk_number = parse_disk_number(&inst);
            let disk_time = add_counter(query, &format!(r"\PhysicalDisk({inst})\% Disk Time"));
            let queue_len = add_counter(
                query,
                &format!(r"\PhysicalDisk({inst})\Current Disk Queue Length"),
            );
            let read_bps = add_counter(
                query,
                &format!(r"\PhysicalDisk({inst})\Disk Read Bytes/sec"),
            );
            let write_bps = add_counter(
                query,
                &format!(r"\PhysicalDisk({inst})\Disk Write Bytes/sec"),
            );
            let avg_read_sec = add_counter(
                query,
                &format!(r"\PhysicalDisk({inst})\Avg. Disk sec/Read"),
            );

            counters.push(DiskCounterSet {
                instance_name: inst,
                physical_disk_number,
                disk_time,
                queue_len,
                read_bps,
                write_bps,
                avg_read_sec,
            });
        }

        // Prime rate counters with an initial collection sample.
        // SAFETY: Query handle is valid.
        unsafe {
            let _ = PdhCollectQueryData(query);
        }

        Ok(Self { query, counters })
    }

    /// Collects current real disk metrics for `_Total` and each physical disk instance.
    pub fn sample(&mut self) -> Result<(DiskMetrics, Vec<DiskMetrics>)> {
        // SAFETY: Query handle is valid and owned by self.
        let status = unsafe { PdhCollectQueryData(self.query) };
        if status != 0 {
            return Err(HgaError::WindowsApi {
                api: "PdhCollectQueryData",
                message: format!("PDH status code 0x{status:08X}"),
            });
        }

        let mut total: Option<DiskMetrics> = None;
        let mut per_disk = Vec::new();

        for set in &self.counters {
            let disk_time_pct = read_double(set.disk_time).min(100.0);
            let current_queue_length = read_double(set.queue_len);
            let read_bytes_per_sec = read_double(set.read_bps);
            let write_bytes_per_sec = read_double(set.write_bps);
            let avg_read_ms = read_double(set.avg_read_sec) * 1000.0;

            let metric = DiskMetrics {
                instance_name: set.instance_name.clone(),
                physical_disk_number: set.physical_disk_number,
                disk_time_pct,
                current_queue_length,
                read_bytes_per_sec,
                write_bytes_per_sec,
                avg_read_ms,
                busy_state: DiskBusyState::Idle,
            };

            if set.instance_name.eq_ignore_ascii_case("_Total") {
                total = Some(metric);
            } else {
                per_disk.push(metric);
            }
        }

        let total_metric = total.unwrap_or(DiskMetrics {
            instance_name: "_Total".to_string(),
            physical_disk_number: None,
            disk_time_pct: 0.0,
            current_queue_length: 0.0,
            read_bytes_per_sec: 0.0,
            write_bytes_per_sec: 0.0,
            avg_read_ms: 0.0,
            busy_state: DiskBusyState::Idle,
        });

        Ok((total_metric, per_disk))
    }
}
