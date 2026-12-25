$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
$env:CARGO_TARGET_DIR = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $env:TEMP "rustpress-release" }
cargo build --release
$out = Join-Path (Get-Location) "dist\windows"
New-Item -ItemType Directory -Force -Path $out, (Join-Path $out "themes"), (Join-Path $out "deploy") | Out-Null
Copy-Item (Join-Path $env:CARGO_TARGET_DIR "release\rustpress.exe") (Join-Path $out "rustpress.exe") -Force
Copy-Item -Recurse -Force "themes\*" (Join-Path $out "themes")
Copy-Item -Recurse -Force "deploy\*" (Join-Path $out "deploy")
Copy-Item "deploy.md" (Join-Path $out "deploy.md") -Force
Write-Host "Windows artifact: $out\rustpress.exe"
