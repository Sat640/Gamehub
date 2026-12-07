//! Clip speichern: passende Video-Stücke + die drei Tonspuren aus dem Ringpuffer
//! zu einer MKV-Datei zusammenfügen.

use super::audio::{AudioEngine, TRACK_NAMES};
use super::ring::{frame_at, CHANNELS, RATE};
use super::video::{self, read_segment_list, segment_index, VideoProcess};
use serde::Serialize;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedClip {
    pub path: String,
    pub name: String,
    pub game: String,
    pub seconds: f64,
    pub size: u64,
}

/// Teil 1 (schnell, während die Aufnahme gesperrt ist): Dateien und Ton einsammeln.
pub struct Prepared {
    work: PathBuf,
    seconds: f64,
}

pub fn prepare(video: &VideoProcess, audio: &AudioEngine, seconds: u32, av_offset_ms: i32, work: &Path) -> Result<Prepared, String> {
    let offset = video.offset().ok_or("Die Aufnahme läuft erst seit wenigen Sekunden. Bitte kurz warten.")?;
    let now_q = super::qpc_100ns() as f64 / 1e7;
    let segs = read_segment_list(&video.dir);
    let Some(last) = segs.last() else {
        return Err("Noch nicht genug aufgenommen. Bitte ein paar Sekunden warten.".into());
    };

    // Gewünschter Beginn in Videozeit
    let want_from = now_q - offset - seconds as f64;
    let mut files: Vec<(String, f64)> = segs.iter().filter(|s| s.end > want_from).map(|s| (s.file.clone(), s.start)).collect();
    // Das gerade entstehende Stück gehört auch dazu (die letzten 0–2 Sekunden)
    if let Some(i) = segment_index(&last.file) {
        let cur = format!("seg{:03}.ts", (i + 1) % video.config.segment_wrap);
        if video.dir.join(&cur).metadata().map(|m| m.len() > 0).unwrap_or(false) {
            files.push((cur, last.end));
        }
    }
    if files.is_empty() {
        files.push((last.file.clone(), last.start));
    }
    let start_video = files[0].1;

    // Video-Stücke direkt hintereinander in eine Datei kopieren (MPEG-TS kann man so verbinden)
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let mut out = std::fs::File::create(work.join("video.ts")).map_err(|e| e.to_string())?;
    for (f, _) in &files {
        let bytes = std::fs::read(video.dir.join(f)).map_err(|e| format!("Video-Stück {f}: {e}"))?;
        out.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    drop(out);

    // Ton: ab dem Zeitpunkt des ersten Bildes bis jetzt
    let audio_start_q = start_video + offset - av_offset_ms as f64 / 1000.0;
    let duration = (now_q - audio_start_q).max(1.0) + 0.5;
    let frames = (duration * RATE as f64) as u64;
    let start_frame = frame_at((audio_start_q * 1e7).max(0.0) as u64, audio.shared.start_100ns);
    for t in 0..3 {
        let samples = audio.read(t, start_frame, frames);
        write_wav(&work.join(format!("track{t}.wav")), &samples).map_err(|e| e.to_string())?;
    }
    Ok(Prepared { work: work.to_path_buf(), seconds: now_q - (start_video + offset) })
}

fn write_wav(path: &Path, samples: &[i16]) -> std::io::Result<()> {
    let data_len = (samples.len() * 2) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let ch = CHANNELS as u16;
    let rate = RATE as u32;
    f.write_all(b"RIFF")?;
    f.write_all(&(36 + data_len).to_le_bytes())?;
    f.write_all(b"WAVEfmt ")?;
    f.write_all(&16u32.to_le_bytes())?;
    f.write_all(&1u16.to_le_bytes())?; // PCM
    f.write_all(&ch.to_le_bytes())?;
    f.write_all(&rate.to_le_bytes())?;
    f.write_all(&(rate * ch as u32 * 2).to_le_bytes())?;
    f.write_all(&(ch * 2).to_le_bytes())?;
    f.write_all(&16u16.to_le_bytes())?;
    f.write_all(b"data")?;
    f.write_all(&data_len.to_le_bytes())?;
    for s in samples {
        f.write_all(&s.to_le_bytes())?;
    }
    f.flush()
}

fn sanitize(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| if "<>:\"/\\|?*".contains(c) || c.is_control() { ' ' } else { c })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().take(60).collect();
    if s.is_empty() { "Clip".into() } else { s }
}

/// Teil 2 (langsamer, ohne Sperre): mit FFmpeg zur MKV zusammenfügen.
pub fn finish(prep: Prepared, folder: &Path, game: &str) -> Result<SavedClip, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("Clip-Ordner kann nicht angelegt werden: {e}"))?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let base = format!("{stamp}_{}", sanitize(game));
    let mut path = folder.join(format!("{base}.mkv"));
    let mut n = 2;
    while path.exists() {
        path = folder.join(format!("{base}_{n}.mkv"));
        n += 1;
    }
    let w = &prep.work;
    let mut args: Vec<String> = vec!["-hide_banner", "-loglevel", "error", "-y", "-i"].into_iter().map(String::from).collect();
    args.push(w.join("video.ts").to_string_lossy().into_owned());
    for t in 0..3 {
        args.push("-i".into());
        args.push(w.join(format!("track{t}.wav")).to_string_lossy().into_owned());
    }
    args.extend(["-map", "0:v:0", "-map", "1:a", "-map", "2:a", "-map", "3:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k"].map(String::from));
    for (i, name) in TRACK_NAMES.iter().enumerate() {
        args.push(format!("-metadata:s:a:{i}"));
        args.push(format!("title={name}"));
        args.push(format!("-disposition:a:{i}"));
        // PC-Ton ist die Standardspur (die hört man in normalen Playern)
        args.push(if i == 2 { "default".into() } else { "0".into() });
    }
    args.extend(["-metadata".into(), format!("title={game}"), "-shortest".into()]);
    args.push(path.to_string_lossy().into_owned());

    let out = video::command(&video::ffmpeg_path())
        .args(&args)
        .output()
        .map_err(|e| format!("FFmpeg konnte nicht gestartet werden: {e}"))?;
    let _ = std::fs::remove_dir_all(w);
    if !out.status.success() || !path.exists() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unbekannter Fehler");
        let _ = std::fs::remove_file(&path);
        return Err(format!("Clip konnte nicht gespeichert werden: {line}"));
    }
    let size = path.metadata().map(|m| m.len()).unwrap_or(0);
    Ok(SavedClip {
        name: path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        path: path.to_string_lossy().into_owned(),
        game: game.to_string(),
        seconds: prep.seconds,
        size,
    })
}
