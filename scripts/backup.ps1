param(
    [string]$DataDir = ".\data",
    [string]$Dest = ".\backup"
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Dest | Out-Null
Copy-Item (Join-Path $DataDir "rustpress.db") (Join-Path $Dest "rustpress.db") -Force
if (Test-Path (Join-Path $DataDir "rustpress.db-wal")) {
    Copy-Item (Join-Path $DataDir "rustpress.db-wal") (Join-Path $Dest "rustpress.db-wal") -Force
}
if (Test-Path (Join-Path $DataDir "rustpress.db-shm")) {
    Copy-Item (Join-Path $DataDir "rustpress.db-shm") (Join-Path $Dest "rustpress.db-shm") -Force
}
$uploads = Join-Path $DataDir "uploads"
if (Test-Path $uploads) {
    Copy-Item -Recurse -Force $uploads (Join-Path $Dest "uploads")
}
Write-Host "Backup written to $Dest"
