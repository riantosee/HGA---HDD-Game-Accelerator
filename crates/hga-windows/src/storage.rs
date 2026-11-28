use std::collections::HashMap;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use hga_core::{DriveInfo, HgaError, MediaKind, Result};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW,
    GetVolumeInformationW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING, STORAGE_BUS_TYPE,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    PropertyStandardQuery, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
    StorageDeviceTrimProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR, DEVICE_TRIM_DESCRIPTOR,
    IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
    VOLUME_DISK_EXTENTS,
};

const DRIVE_FIXED: u32 = 3;
// WinIoCtl.h: CTL_CODE(IOCTL_VOLUME_BASE ('V' = 0x56), 0, METHOD_BUFFERED, FILE_ANY_ACCESS)
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

struct OwnedHandle(HANDLE);

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: Valid Win32 handle owned exclusively by this guard.
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn wide_buf_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

fn open_volume_metadata_handle(drive_letter: &str) -> Option<OwnedHandle> {
    // `dwDesiredAccess = 0` allows querying storage metadata as a standard non-admin user.
    let device_path = format!("\\\\.\\{}:", drive_letter.trim_end_matches([':', '\\']));
    let wide = to_wide_null(&device_path);
    // SAFETY: Null-terminated UTF-16 path passed to CreateFileW with metadata-only access.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(wide.as_ptr()),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
    }
    .ok()?;
    if handle.is_invalid() {
        return None;
    }
    Some(OwnedHandle(handle))
}

fn query_physical_disk_number(handle: HANDLE) -> Option<u32> {
    let mut extents = VOLUME_DISK_EXTENTS::default();
    let mut bytes_returned = 0u32;
    // SAFETY: Output buffer is a properly aligned VOLUME_DISK_EXTENTS struct.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
            None,
            0,
            Some((&mut extents as *mut VOLUME_DISK_EXTENTS).cast()),
            std::mem::size_of::<VOLUME_DISK_EXTENTS>() as u32,
            Some(&mut bytes_returned),
            None,
        )
    };
    if ok.is_ok() && extents.NumberOfDiskExtents >= 1 {
        Some(extents.Extents[0].DiskNumber)
    } else {
        None
    }
}

fn query_seek_penalty(handle: HANDLE) -> Option<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceSeekPenaltyProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc = DEVICE_SEEK_PENALTY_DESCRIPTOR::default();
    let mut bytes_returned = 0u32;
    // SAFETY: Standard storage query struct and output descriptor.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_SEEK_PENALTY_DESCRIPTOR).cast()),
            std::mem::size_of::<DEVICE_SEEK_PENALTY_DESCRIPTOR>() as u32,
            Some(&mut bytes_returned),
            None,
        )
    };
    if ok.is_ok() {
        Some(desc.IncursSeekPenalty.as_bool())
    } else {
        None
    }
}

fn query_trim_enabled(handle: HANDLE) -> Option<bool> {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceTrimProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut desc = DEVICE_TRIM_DESCRIPTOR::default();
    let mut bytes_returned = 0u32;
    // SAFETY: Standard storage query struct and output descriptor.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some((&mut desc as *mut DEVICE_TRIM_DESCRIPTOR).cast()),
            std::mem::size_of::<DEVICE_TRIM_DESCRIPTOR>() as u32,
            Some(&mut bytes_returned),
            None,
        )
    };
    if ok.is_ok() {
        Some(desc.TrimEnabled.as_bool())
    } else {
        None
    }
}

fn bus_type_name(bus: STORAGE_BUS_TYPE) -> &'static str {
    match bus.0 {
        1 => "SCSI",
        2 => "ATAPI",
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        14 => "Virtual",
        17 => "NVMe",
        _ => "Unknown",
    }
}

fn extract_cstr_at(buf: &[u8], offset: u32) -> String {
    let idx = offset as usize;
    if idx == 0 || idx >= buf.len() {
        return String::new();
    }
    let slice = &buf[idx..];
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn query_device_descriptor(handle: HANDLE) -> (String, String) {
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        AdditionalParameters: [0],
    };
    let mut buf = vec![0u8; 1024];
    let mut bytes_returned = 0u32;
    // SAFETY: Buffer is 1024 bytes, larger than STORAGE_DEVICE_DESCRIPTOR header.
    let ok = unsafe {
        DeviceIoControl(
            handle,
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&query as *const STORAGE_PROPERTY_QUERY).cast()),
            std::mem::size_of::<STORAGE_PROPERTY_QUERY>() as u32,
            Some(buf.as_mut_ptr().cast()),
            buf.len() as u32,
            Some(&mut bytes_returned),
            None,
        )
    };
    if ok.is_err() || (bytes_returned as usize) < std::mem::size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
        return ("Unknown Storage Device".to_string(), "Unknown".to_string());
    }

    // SAFETY: `bytes_returned` verified >= size_of::<STORAGE_DEVICE_DESCRIPTOR>().
    let desc = unsafe { &*(buf.as_ptr().cast::<STORAGE_DEVICE_DESCRIPTOR>()) };
    let vendor = extract_cstr_at(&buf[..bytes_returned as usize], desc.VendorIdOffset);
    let product = extract_cstr_at(&buf[..bytes_returned as usize], desc.ProductIdOffset);
    let model = match (vendor.is_empty(), product.is_empty()) {
        (false, false) => format!("{vendor} {product}"),
        (true, false) => product,
        (false, true) => vendor,
        (true, true) => "Fixed Disk".to_string(),
    };
    let bus = bus_type_name(desc.BusType).to_string();
    (model, bus)
}

fn classify_media(
    seek_penalty: Option<bool>,
    trim_enabled: Option<bool>,
    bus_type: &str,
) -> (MediaKind, String) {
    if seek_penalty == Some(true) {
        return (
            MediaKind::Hdd,
            "Seek penalty reported by Windows storage stack (mechanical HDD)".to_string(),
        );
    }
    if bus_type == "NVMe" {
        return (MediaKind::Ssd, "NVMe solid-state storage".to_string());
    }
    match (seek_penalty, trim_enabled) {
        (Some(true), _) => (
            MediaKind::Hdd,
            "Seek penalty reported by Windows storage stack (mechanical HDD)".to_string(),
        ),
        (Some(false), Some(true)) => (
            MediaKind::Ssd,
            "No seek penalty & TRIM enabled (SSD)".to_string(),
        ),
        (Some(false), _) => (MediaKind::Ssd, "No seek penalty reported (SSD)".to_string()),
        (None, Some(false)) => (
            MediaKind::Hdd,
            "Seek penalty unavailable; TRIM disabled (inferred HDD)".to_string(),
        ),
        (None, Some(true)) => (
            MediaKind::Ssd,
            "Seek penalty unavailable; TRIM enabled (inferred SSD)".to_string(),
        ),
        (None, None) => (
            MediaKind::Unknown,
            "Storage controller did not report seek penalty or TRIM; manual override available"
                .to_string(),
        ),
    }
}

/// Enumerates all fixed local drives and inspects their physical media properties.
pub fn enumerate_fixed_drives(overrides: &HashMap<String, MediaKind>) -> Result<Vec<DriveInfo>> {
    let mut raw_buf = vec![0u16; 512];
    // SAFETY: Buffer receives null-separated drive root strings terminated by double null.
    let len = unsafe { GetLogicalDriveStringsW(Some(&mut raw_buf)) } as usize;
    if len == 0 {
        return Err(HgaError::WindowsApi {
            api: "GetLogicalDriveStringsW",
            message: "Failed to enumerate logical drives".to_string(),
        });
    }

    let mut drives = Vec::new();
    let mut start = 0usize;
    while start < len {
        let Some(rel_end) = raw_buf[start..len].iter().position(|&c| c == 0) else {
            break;
        };
        if rel_end == 0 {
            break;
        }
        let end = start + rel_end;
        let root = String::from_utf16_lossy(&raw_buf[start..end]);
        start = end + 1;

        let root_wide = to_wide_null(&root);
        // SAFETY: Null-terminated drive root such as "C:\\".
        let drive_type = unsafe { GetDriveTypeW(PCWSTR(root_wide.as_ptr())) };
        if drive_type != DRIVE_FIXED {
            continue;
        }

        let letter = root.chars().next().unwrap_or('?').to_ascii_uppercase().to_string();

        let mut total_bytes = 0u64;
        let mut free_bytes = 0u64;
        // SAFETY: Valid pointers for drive capacity output.
        unsafe {
            let _ = GetDiskFreeSpaceExW(
                PCWSTR(root_wide.as_ptr()),
                None,
                Some(&mut total_bytes),
                Some(&mut free_bytes),
            );
        }

        let mut vol_name_buf = [0u16; 261];
        let mut fs_name_buf = [0u16; 64];
        // SAFETY: Output buffers sized according to MAX_PATH + 1.
        unsafe {
            let _ = GetVolumeInformationW(
                PCWSTR(root_wide.as_ptr()),
                Some(&mut vol_name_buf),
                None,
                None,
                None,
                Some(&mut fs_name_buf),
            );
        }
        let volume_label = wide_buf_to_string(&vol_name_buf);
        let filesystem = wide_buf_to_string(&fs_name_buf);

        let (physical_disk_number, seek_penalty, trim_enabled, model, bus_type) =
            if let Some(handle) = open_volume_metadata_handle(&letter) {
                let disk_num = query_physical_disk_number(handle.0);
                let seek = query_seek_penalty(handle.0);
                let trim = query_trim_enabled(handle.0);
                let (model, bus) = query_device_descriptor(handle.0);
                (disk_num, seek, trim, model, bus)
            } else {
                (
                    None,
                    None,
                    None,
                    "Fixed Drive".to_string(),
                    "Unknown".to_string(),
                )
            };

        let (detected_media, detection_notes) =
            classify_media(seek_penalty, trim_enabled, &bus_type);
        let override_media = overrides.get(&letter).copied();
        let effective_media = override_media.unwrap_or(detected_media);

        drives.push(DriveInfo {
            drive_letter: letter,
            volume_label,
            filesystem,
            physical_disk_number,
            model,
            bus_type,
            total_bytes,
            free_bytes,
            incurs_seek_penalty: seek_penalty,
            trim_enabled,
            detected_media,
            override_media,
            effective_media,
            detection_notes,
        });
    }

    Ok(drives)
}

/// Extracts uppercase single-letter drive identifier (e.g. `"D"`) from an absolute Windows path.
pub fn drive_letter_for_path(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    let trimmed = s.strip_prefix(r"\\?\").unwrap_or(&s);
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        Some((bytes[0] as char).to_ascii_uppercase().to_string())
    } else {
        None
    }
}
