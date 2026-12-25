param(
    [string]$InstallDir = "C:\RustPress",
    [string]$DataDir = "C:\RustPress\data",
    [string]$ServiceName = "RustPress"
)
$ErrorActionPreference = "Stop"
$staged = Join-Path $DataDir "updates\rustpress.exe"
if (-not (Test-Path $staged)) { throw "No staged update at $staged" }
sc.exe stop $ServiceName | Out-Null
Copy-Item $staged (Join-Path $InstallDir "rustpress.exe") -Force
sc.exe start $ServiceName
Write-Host "Replaced rustpress.exe and started $ServiceName"
