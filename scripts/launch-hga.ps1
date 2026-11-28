# Launches the standalone HDD Game Accelerator desktop application
$ErrorActionPreference = 'Stop'
$portableExe = "D:\hga-build\portable\HDD-Game-Accelerator.exe"
if (!(Test-Path $portableExe)) {
  Write-Error "Portable build not found at $portableExe. Run scripts\build-release.ps1 first."
}
Start-Process -FilePath $portableExe -WorkingDirectory (Split-Path $portableExe)
