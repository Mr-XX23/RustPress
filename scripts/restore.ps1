param(
    [string]$DataDir = ".\data",
    [string]$Backup = ".\backup"
)
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
Copy-Item (Join-Path $Backup "rustpress.db") (Join-Path $DataDir "rustpress.db") -Force
foreach ($extra in @("rustpress.db-wal", "rustpress.db-shm")) {
    $src = Join-Path $Backup $extra
    $dst = Join-Path $DataDir $extra
    if (Test-Path $src) { Copy-Item $src $dst -Force } elseif (Test-Path $dst) { Remove-Item $dst -Force }
}
if (Test-Path (Join-Path $Backup "uploads")) {
    if (Test-Path (Join-Path $DataDir "uploads")) { Remove-Item -Recurse -Force (Join-Path $DataDir "uploads") }
    Copy-Item -Recurse -Force (Join-Path $Backup "uploads") (Join-Path $DataDir "uploads")
}
Write-Host "Restored backup into $DataDir"
