# Run as Administrator. Installs a Windows service that starts rustpress.exe.
param(
    [string]$InstallDir = "C:\RustPress",
    [string]$DataDir = "C:\RustPress\data",
    [string]$ServiceName = "RustPress"
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $InstallDir, $DataDir | Out-Null
$exe = Join-Path $InstallDir "rustpress.exe"
if (-not (Test-Path $exe)) {
    throw "Place rustpress.exe in $InstallDir before installing the service."
}

$envFile = Join-Path $InstallDir "rustpress.env.cmd"
@"
set RUSTPRESS_BIND=127.0.0.1:8080
set RUSTPRESS_DATA=$DataDir
set RUSTPRESS_DATABASE=$DataDir\rustpress.db
set RUSTPRESS_THEMES=$InstallDir\themes
set RUSTPRESS_PUBLIC_URL=https://example.com
"@ | Set-Content -Path $envFile -Encoding ASCII

$bin = "cmd.exe /c `"$envFile && `"$exe`"`""
if (Get-Service -Name $ServiceName -ErrorAction SilentlyContinue) {
    sc.exe stop $ServiceName | Out-Null
    sc.exe delete $ServiceName | Out-Null
}
sc.exe create $ServiceName binPath= $bin start= auto
sc.exe description $ServiceName "RustPress publishing site"
Write-Host "Created service $ServiceName. Start with: sc.exe start $ServiceName"
