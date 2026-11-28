pub mod dialog;
pub mod elevation;
pub mod etw;
pub mod io;
pub mod memory;
pub mod pdh;
pub mod process;
pub mod registry;
pub mod storage;

pub use dialog::{pick_executable_dialog, pick_folder_dialog};
pub use elevation::is_process_elevated;
pub use etw::{capture_etw_file_reads, EtwFileObservation};
pub use registry::read_steam_install_path;
pub use io::{read_file_sequential_cached, read_file_unbuffered_cold, BackgroundIoGuard};
pub use memory::{query_memory_status, RawMemoryInfo};
pub use pdh::DiskPdhMonitor;
pub use process::{
    is_process_alive, list_running_processes, query_process_image_path, query_process_telemetry,
    ProcessEntry, ProcessTelemetry,
};
pub use storage::{drive_letter_for_path, enumerate_fixed_drives};
