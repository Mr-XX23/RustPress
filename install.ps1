# RustPress Windows Installer
# Usage: irm https://raw.githubusercontent.com/Mr-XX23/RustPress/main/install.ps1 | iex
$ErrorActionPreference = "Stop"

$Repo = "Mr-XX23/RustPress"
$InstallDir = if ($env:RUSTPRESS_INSTALL_DIR) { $env:RUSTPRESS_INSTALL_DIR } else { Join-Path $HOME "RustPress" }

Write-Host "Fetching latest RustPress release from GitHub..." -ForegroundColor Cyan
$Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "RustPress-Installer" }
$Tag = $Release.tag_name
$Asset = $Release.assets | Where-Object { $_.name -like "*windows-x64.zip" } | Select-Object -First 1

if (-not $Asset) {
  throw "No windows-x64.zip release asset found for $Tag. Check https://github.com/$Repo/releases/tag/$Tag"
}

$TmpZip = Join-Path $env:TEMP $Asset.name
Write-Host "Downloading $($Asset.name) ($Tag)..." -ForegroundColor Cyan
Invoke-WebRequest -Uri $Asset.browser_download_url -OutFile $TmpZip

New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Write-Host "Installing into $InstallDir..." -ForegroundColor Cyan
Expand-Archive -Path $TmpZip -DestinationPath $InstallDir -Force
Remove-Item -Path $TmpZip -Force -ErrorAction SilentlyContinue

Write-Host ""
Write-Host "RustPress $Tag installed to: $InstallDir" -ForegroundColor Green
Write-Host "To start your site:" -ForegroundColor White
Write-Host "  cd `"$InstallDir`"" -ForegroundColor Yellow
Write-Host "  .\rustpress.exe" -ForegroundColor Yellow
Write-Host "Then open http://127.0.0.1:8080 in your browser to finish the 30-second setup!" -ForegroundColor Cyan
