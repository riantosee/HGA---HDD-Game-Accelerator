# Activates the portable Rust GNU + w64devkit toolchain installed on D:\hga-toolchain
$env:RUSTUP_HOME = "D:\hga-toolchain\rustup"
$env:CARGO_HOME = "D:\hga-toolchain\cargo"
$env:CARGO_TARGET_DIR = "D:\hga-build\target"
$env:CARGO_BUILD_JOBS = "2"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS = "-C link-self-contained=yes"
$env:PATH = "D:\hga-toolchain\cargo\bin;D:\hga-toolchain\w64devkit\bin;$env:PATH"
Write-Host "HGA Dev Environment Ready:" -ForegroundColor Green
Write-Host "  rustc : $(rustc --version)"
Write-Host "  cargo : $(cargo --version)"
Write-Host "  gcc   : $((gcc --version | Select-Object -First 1))"
Write-Host "  target: $env:CARGO_TARGET_DIR"
