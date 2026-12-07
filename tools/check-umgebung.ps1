# GameHub: prüft, ob alles zum Bauen installiert ist, und zeigt Windows-Version und Grafikkarte.
# Ausführen in PowerShell:  powershell -ExecutionPolicy Bypass -File .\tools\check-umgebung.ps1

$ErrorActionPreference = 'SilentlyContinue'
function Ver($cmd) {
  if (Get-Command $cmd) { (& $cmd --version 2>&1 | Select-Object -First 1) } else { 'FEHLT' }
}
"git:      " + (Ver git)
"node:     " + (Ver node)
"npm:      " + (Ver npm.cmd)
"rustc:    " + (Ver rustc)
"cargo:    " + (Ver cargo)
"rustup:   " + $(if (Get-Command rustup) { rustup show active-toolchain } else { 'FEHLT' })
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$bt = if (Test-Path $vswhere) { & $vswhere -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property displayName }
"C++ Build Tools: " + $(if ($bt) { $bt -join ', ' } else { 'FEHLT' })
$key = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
$wv = (Get-ItemProperty "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$key").pv
if (-not $wv) { $wv = (Get-ItemProperty "HKCU:\Software\Microsoft\EdgeUpdate\Clients\$key").pv }
"WebView2: " + $(if ($wv) { $wv } else { 'FEHLT' })
$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
"Windows:  $($os.ProductName) $($os.DisplayVersion) - Build $($os.CurrentBuildNumber).$($os.UBR)"
Get-CimInstance Win32_VideoController | ForEach-Object { "Grafik:   $($_.Name) (Treiber $($_.DriverVersion))" }
"Skripte:  " + (Get-ExecutionPolicy -Scope CurrentUser)
