# Builds an optimized standalone release package (uses CARGO_TARGET_DIR if set, otherwise ./target)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }

Write-Host "1/3 Building frontend bundle..." -ForegroundColor Cyan
Set-Location "$root\apps\desktop"
npm run build

Write-Host "2/3 Compiling optimized release binary..." -ForegroundColor Cyan
Set-Location $root
cargo build --release -p hga-desktop --features custom-protocol

Write-Host "3/3 Staging standalone portable folder..." -ForegroundColor Cyan
$outDir = Join-Path $root "dist-release"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
Copy-Item (Join-Path $targetDir "release\hga-desktop.exe") (Join-Path $outDir "HDD-Game-Accelerator.exe") -Force
Copy-Item (Join-Path $root "LICENSE"), (Join-Path $root "DISCLAIMER.md"), (Join-Path $root "README.md") $outDir -Force
$loader = Get-ChildItem (Join-Path $targetDir "release\build") -Recurse -Filter "WebView2Loader.dll" -ErrorAction SilentlyContinue | Where-Object { $_.DirectoryName -match 'x64' } | Select-Object -First 1
if ($loader) {
  Copy-Item $loader.FullName (Join-Path $outDir "WebView2Loader.dll") -Force
}
Get-ChildItem $outDir | Select-Object Name, @{N='MB';E={[math]::Round($_.Length/1MB,2)}} | Format-Table -AutoSize
