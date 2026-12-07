# Lädt FFmpeg (mit NVENC, AMF, Quick Sync und x264) für die lokale Entwicklung herunter
# und legt es dorthin, wo Tauri es beim Bauen erwartet.
# Ausführen im Projektordner:  powershell -ExecutionPolicy Bypass -File .\tools\get-ffmpeg.ps1

$ErrorActionPreference = 'Stop'
$url = 'https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip'
$tmp = Join-Path $env:TEMP 'gamehub-ffmpeg'
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $tmp | Out-Null
Write-Host "Lade FFmpeg herunter (ca. 150 MB) ..."
Invoke-WebRequest $url -OutFile "$tmp\ffmpeg.zip"
Expand-Archive "$tmp\ffmpeg.zip" -DestinationPath $tmp
$exe = Get-ChildItem $tmp -Recurse -Filter ffmpeg.exe | Select-Object -First 1
New-Item -ItemType Directory -Force "src-tauri\binaries" | Out-Null
Copy-Item $exe.FullName "src-tauri\binaries\ffmpeg-x86_64-pc-windows-msvc.exe" -Force
Remove-Item $tmp -Recurse -Force
Write-Host "Fertig: src-tauri\binaries\ffmpeg-x86_64-pc-windows-msvc.exe"
