# Collects what a release contains: the installer, the portable version and their checksums.
# Run after: npx @tauri-apps/cli@2 build --bundles nsis
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$dist = Join-Path $root 'dist'
$version = (Get-Content (Join-Path $root 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json).version
$exe = Join-Path $root 'target/release/RustyTranslationNow.exe'
$setup = Join-Path $root "target/release/bundle/nsis/RustyTranslationNow_${version}_x64-setup.exe"
New-Item -ItemType Directory -Force $dist | Out-Null
Copy-Item $exe, $setup $dist -Force

$portable = Join-Path $root 'target/portable/RustyTranslationNow'
New-Item -ItemType Directory -Force $portable | Out-Null
Copy-Item $exe $portable -Force
@'
This file makes the program portable: settings, recordings and the log are kept in the folder
"data" next to it. Without this file they are kept in your Windows user folder.
API keys are always kept in Windows Credential Manager of this computer, never in a file.
'@ | Set-Content (Join-Path $portable 'portable.txt') -Encoding ascii
$zip = Join-Path $dist "RustyTranslationNow_${version}_portable.zip"
Compress-Archive -Path (Join-Path $portable 'RustyTranslationNow.exe'), (Join-Path $portable 'portable.txt') -DestinationPath $zip -Force

$files = @('RustyTranslationNow.exe', (Split-Path $setup -Leaf), (Split-Path $zip -Leaf)) | ForEach-Object { Get-Item (Join-Path $dist $_) }
$files | ForEach-Object { "$((Get-FileHash $_ -Algorithm SHA256).Hash.ToLower())  $($_.Name)" } | Set-Content (Join-Path $dist 'SHA256SUMS.txt') -Encoding ascii
$files | Select-Object Name, @{ n = 'MB'; e = { [math]::Round($_.Length / 1MB, 1) } } | Format-Table -AutoSize
