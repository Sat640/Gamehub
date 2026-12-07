# GameHub

Windows-Desktop-App für Spiele, Musik, Discord, Programme und Clips.
Gebaut mit **Tauri 2** (Rust) und **React + TypeScript**.

## Stand

| Etappe | Inhalt | Status |
|---|---|---|
| 1 | Grundgerüst: Kachel-Übersicht, Overlay, Tray, Autostart, Einstellungen | fertig |
| 2 | Spiele-Bibliothek | fertig |
| 3 | Programme, Discord, Musik | fertig |
| 4 | Clipping (Replay-Puffer) | fertig (Test auf echter Hardware steht aus) |
| 5 | Clips-Galerie und Editor | fertig |
| 6 | Cloud | offen |

## Fertige App herunterladen (ohne etwas zu installieren)

GitHub baut die App bei jeder Änderung automatisch auf einem Windows-Rechner
(Datei `.github/workflows/windows-build.yml`, dauert ca. 10–15 Minuten).

Download: **https://github.com/Sat640/Gamehub/releases/tag/latest-build**

- `GameHub_…_x64-setup.exe` – Installer (empfohlen)
- `GameHub-portable.zip` – ohne Installation: entpacken, `GameHub.exe` starten

Da die App nicht signiert ist, warnt Windows beim ersten Start („Der Computer wurde durch Windows geschützt").
Dann auf **Weitere Informationen** → **Trotzdem ausführen** klicken.

## Selbst bauen: Voraussetzungen (einmalig)

In **PowerShell** (Startmenü → „PowerShell" tippen) nacheinander ausführen:

```powershell
winget install --id Git.Git -e
winget install --id OpenJS.NodeJS.LTS -e
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

Danach PowerShell **schließen und neu öffnen** und:

```powershell
rustup default stable-msvc
Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
```

WebView2 ist bei Windows 10/11 normalerweise schon dabei. Falls nicht:
`winget install --id Microsoft.EdgeWebView2Runtime -e`

Prüfen, ob alles da ist:

```powershell
powershell -ExecutionPolicy Bypass -File .\tools\check-umgebung.ps1
```

## Starten (Entwicklung)

```powershell
cd $HOME\Documents\gamehub
npm install
powershell -ExecutionPolicy Bypass -File .\tools\get-ffmpeg.ps1
npm run tauri dev
```

Der erste Start dauert einige Minuten (Rust kompiliert alles einmal). Danach geht es schnell.
Änderungen an der Oberfläche (`src/`) erscheinen sofort, Änderungen an Rust (`src-tauri/`) starten die App neu.

## Installer bauen

```powershell
npm run tauri build
```

Die Installer liegen danach in `src-tauri\target\release\bundle\` (`nsis\*.exe` und `msi\*.msi`).

## Ordner

```
src/                 Oberfläche (React)
  apps/              Hauptfenster, Overlay, abgelöstes Fenster
  components/        Übersicht, große Ansicht, Titelleiste, Einstellungen
  widgets/           Die Bereiche (Kachel + Detail-Ansicht)
  lib/api.ts         Aufrufe an die Rust-Seite
src-tauri/           Rust-Teil
  src/lib.rs         Start, Fenster-Verhalten, Befehle
  src/tray.rs        Symbol im Infobereich
  src/overlay.rs     Overlay über dem Spiel
  src/hotkeys.rs     Globale Tastenkombinationen
  src/settings.rs    Einstellungen (JSON)
  src/sysinfo.rs     Windows-Version, Grafikkarte, Encoder-Wahl
  src/icons.rs       Symbol aus einer .exe als PNG
  src/games/         Spiele finden (Steam, Epic, EA, Ubisoft, Riot), Cover, Starten
  src/music/         Lokaler Player (rodio) und Spotify (Web API, PKCE)
  src/programs.rs    Schnellstartleiste
  src/discord.rs     Discord-Status und -Start
  src/process.rs     Prozessliste
  src/clips/         Replay-Puffer: FFmpeg-Video, WASAPI-Ton (3 Spuren), Speichern
tools/               Hilfsskripte
```

## Einstellungen

Gespeichert in `%APPDATA%\GameHub\settings.json`. Die Datei kann man löschen, dann gelten wieder die Standardwerte.

## Spiele-Bibliothek

- Gefunden werden: **Steam** (`libraryfolders.vdf`, `appmanifest_*.acf`), **Epic** (`*.item`-Manifeste),
  **EA App**, **Ubisoft Connect** und **Riot** (Valorant, League of Legends) über die Registry.
- Weitere Spiele: „Spiel hinzufügen" und die `.exe` auswählen.
- Cover kommen von der Steam-CDN. Spiele anderer Plattformen werden per Namen im Steam-Shop gesucht.
  Ohne Treffer erscheint ein Platzhalter mit Symbol und Name. Eigenes Cover: Rechtsklick → „Cover ändern".
- Zwischenspeicher: `%APPDATA%\GameHub\covers` und `icons`. Favoriten usw.: `%APPDATA%\GameHub\library.json`.

## Musik

- **Lokal:** Musikordner wählen (mp3, flac, ogg, wav, mit Unterordnern). Die Wiedergabe läuft in Rust weiter,
  auch wenn alle Fenster geschlossen sind.
- **Spotify:** Eigene App im [Spotify Developer Dashboard](https://developer.spotify.com/dashboard) anlegen,
  Redirect URI `http://127.0.0.1:43821/callback`, Häkchen bei „Web API", Client ID in GameHub eintragen.
  Steuern geht nur mit Spotify Premium. Die Anmeldung wird verschlüsselt in `%APPDATA%\GameHub\spotify.dat` gespeichert.
- **Mini-Player:** Leiste unten im Fenster und im Overlay, sobald etwas läuft.

## Clipping (Replay-Puffer)

- **Video:** FFmpeg mit `ddagrab` (Desktop Duplication auf der GPU) und Hardware-Encoder
  (NVENC/AMF/Quick Sync, sonst x264). FFmpeg schreibt laufend 2-Sekunden-Stücke nach `%TEMP%\GameHub\replay`
  und überschreibt die ältesten (Ringpuffer).
- **Ton:** drei getrennte Spuren über WASAPI in Rust: Mikrofon, nur Discord (Process Loopback auf den
  Discord-Hauptprozess inkl. Unterprozesse) und PC-Ton ohne Discord. Ohne Discord: normaler System-Loopback.
  Process Loopback braucht Windows 11 oder Windows 10 Build 20348+.
- **Synchron:** Jedes Audiopaket wird anhand seines QPC-Zeitstempels einsortiert. Die Videozeit wird über die
  Fortschrittsmeldungen von FFmpeg auf dieselbe QPC-Zeitachse umgerechnet. Feinkorrektur: Einstellung „Ton-Versatz".
- **Speichern** (Standard `Alt+F10`): MKV mit 1 Videospur und 3 benannten Tonspuren („Mikrofon", „Discord", „PC-Ton")
  in `Videos\GameHub` (änderbar). Dateiname: Datum, Uhrzeit und erkanntes Spiel.
- **FFmpeg** wird beim Bauen automatisch heruntergeladen (GPL-Build von BtbN/FFmpeg-Builds) und als `ffmpeg.exe`
  neben GameHub installiert. Für lokales Bauen: `tools\get-ffmpeg.ps1` ausführen.

## Clip-Galerie und Editor

- Clips → Reiter **Galerie**: alle Clips mit Vorschaubild, Länge, Datum und Spiel. Rechtsklick: Umbenennen, Im Explorer zeigen,
  Löschen (Papierkorb).
- Klick auf einen Clip öffnet den **Editor** (eigenes Fenster): Vorschau, Zeitleiste mit Start/Ende (Tasten I/O),
  jede Tonspur mit Wellenform, Lautstärke (0–200 %), Stumm, Bass und Höhen.
- **Export** nach `Clip-Ordner\Exporte`: MP4 (Spuren gemischt, zum Teilen) oder MKV (Spuren getrennt), Qualität wählbar.

## Aussehen anpassen

Pinsel-Symbol oben rechts: Hintergrund (Vorlagen oder eigenes Bild, mit Abdunkeln/Unschärfe), Akzentfarbe,
Deckkraft der Kacheln, Banner ein/aus, Kacheln ein/aus, Breite und Reihenfolge.

## YouTube Music und andere Apps

- **YouTube Music:** öffnet music.youtube.com in einem eigenen Fenster (Anmeldung bleibt gespeichert). Steuerung über
  GameHub, Mini-Player und Overlay. Schließen versteckt das Fenster nur, die Musik läuft weiter.
- **Andere Apps:** Über die Windows-Mediensteuerung zeigt und steuert GameHub, was in anderen Apps läuft
  (Browser, Spotify-App usw.).

## Verhalten

- **Übersicht:** Alle Bereiche als Kacheln auf einem Bildschirm. Klick auf eine Kachel öffnet sie groß.
  Der Knopf oben rechts in der großen Ansicht löst sie als eigenes kleines Fenster ab (bleibt im Vordergrund, abschaltbar über die Pinnnadel).
- **Overlay:** `Alt+G` (änderbar) zeigt die Übersicht über dem Spiel. `Esc`, `Alt+G` oder ein Klick ins Leere schließt es,
  danach ist das Spiel wieder im Vordergrund. Geht bei Spielen im Fenster- oder randlosen Modus, nicht bei exklusivem Vollbild.

- **X-Button** versteckt das Fenster im Infobereich (abschaltbar). Beenden über Rechtsklick auf das Symbol → „Beenden".
- **Mit Windows starten** trägt GameHub in den Autostart ein (sichtbar im Task-Manager unter „Autostart").
- **Minimiert starten** gilt nur beim automatischen Start mit Windows. Startest du GameHub selbst, erscheint immer das Fenster.
- Startet man GameHub ein zweites Mal, wird das schon laufende Fenster nach vorne geholt.
