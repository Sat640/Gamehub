import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Download, Pause, Play, RotateCcw, SkipBack, Volume2, VolumeX } from "lucide-react";
import { Titlebar } from "../components/Titlebar";
import { Toaster } from "../components/Toaster";
import { AppearanceProvider } from "../lib/appearance";
import { computePeaks, MixPlayer, type TrackMix } from "../editor/mixer";
import { formatSize } from "../lib/replay";
import { toast } from "../lib/toast";

interface EditorData {
  path: string;
  name: string;
  duration: number;
  preview: string;
  tracks: { title: string; wav: string }[];
  width: number;
  height: number;
}

const DEFAULT_MIX: TrackMix = { volume: 1, muted: false, bass: 0, treble: 0 };
const TRACK_COLORS = ["#5aa9e6", "#8f7cf0", "#f2913d", "#4fb477"];

function fmt(t: number, precise = false) {
  if (!isFinite(t) || t < 0) t = 0;
  const m = Math.floor(t / 60);
  const s = t % 60;
  return precise ? `${m}:${s.toFixed(1).padStart(4, "0")}` : `${m}:${Math.floor(s).toString().padStart(2, "0")}`;
}

export function EditorApp({ clipPath }: { clipPath: string }) {
  const [data, setData] = useState<EditorData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loadingAudio, setLoadingAudio] = useState(true);

  useEffect(() => {
    invoke<EditorData>("editor_prepare", { path: clipPath })
      .then(setData)
      .catch((e) => setError(String(e)));
  }, [clipPath]);

  return (
    <AppearanceProvider>
    <div className="app editor-app">
      <Titlebar title={data ? `Editor · ${data.name}` : "Clip-Editor"} />
      {error && (
        <div className="editor-center">
          <div className="alert">{error}</div>
        </div>
      )}
      {!data && !error && (
        <div className="editor-center">
          <div className="spinner" />
          <p className="muted">Bereite den Clip vor …</p>
        </div>
      )}
      {data && <Editor data={data} loadingAudio={loadingAudio} setLoadingAudio={setLoadingAudio} />}
      <Toaster />
    </div>
    </AppearanceProvider>
  );
}

function Editor({ data, loadingAudio, setLoadingAudio }: { data: EditorData; loadingAudio: boolean; setLoadingAudio: (v: boolean) => void }) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const playerRef = useRef<MixPlayer | null>(null);
  const [peaks, setPeaks] = useState<Float32Array[]>([]);
  const [mix, setMix] = useState<TrackMix[]>(() => data.tracks.map(() => ({ ...DEFAULT_MIX })));
  const [time, setTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [range, setRange] = useState<[number, number]>([0, data.duration]);
  const rangeRef = useRef(range);
  rangeRef.current = range;

  // Tonspuren laden
  useEffect(() => {
    const p = new MixPlayer();
    playerRef.current = p;
    setLoadingAudio(true);
    p.load(data.tracks.map((t) => convertFileSrc(t.wav)))
      .then(() => {
        setPeaks(p.buffers.map((b) => computePeaks(b, 1600)));
        data.tracks.forEach((_, i) => p.setMix(i, DEFAULT_MIX));
        setLoadingAudio(false);
      })
      .catch((e) => {
        toast(String(e), "error");
        setLoadingAudio(false);
      });
    return () => p.close();
  }, [data]);

  useEffect(() => {
    mix.forEach((m, i) => playerRef.current?.setMix(i, m));
  }, [mix]);

  // Video und Ton synchron halten
  useEffect(() => {
    const v = videoRef.current;
    if (!v) return;
    const onPlay = () => {
      const [s, e] = rangeRef.current;
      if (v.currentTime < s || v.currentTime >= e - 0.05) v.currentTime = s;
      playerRef.current?.play(v.currentTime);
      setPlaying(true);
    };
    const onPause = () => {
      playerRef.current?.stop();
      setPlaying(false);
    };
    const onSeeked = () => {
      if (!v.paused) playerRef.current?.play(v.currentTime);
      setTime(v.currentTime);
    };
    v.addEventListener("play", onPlay);
    v.addEventListener("pause", onPause);
    v.addEventListener("seeked", onSeeked);
    let raf = 0;
    const tick = () => {
      const t = v.currentTime;
      setTime(t);
      const p = playerRef.current;
      if (!v.paused && p) {
        if (t >= rangeRef.current[1]) {
          v.pause();
          v.currentTime = rangeRef.current[0];
        } else if (Math.abs(p.position() - t) > 0.06) {
          p.play(t);
        }
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      v.removeEventListener("play", onPlay);
      v.removeEventListener("pause", onPause);
      v.removeEventListener("seeked", onSeeked);
    };
  }, []);

  const togglePlay = useCallback(() => {
    const v = videoRef.current;
    if (!v) return;
    if (v.paused) void v.play();
    else v.pause();
  }, []);

  const seek = useCallback((t: number) => {
    const v = videoRef.current;
    if (!v) return;
    v.currentTime = Math.max(0, Math.min(data.duration, t));
    setTime(v.currentTime);
  }, [data.duration]);

  const setStart = useCallback(() => {
    const t = videoRef.current?.currentTime ?? 0;
    setRange(([, e]) => [Math.min(t, e - 0.5), e]);
  }, []);
  const setEnd = useCallback(() => {
    const t = videoRef.current?.currentTime ?? 0;
    setRange(([s]) => [s, Math.max(t, s + 0.5)]);
  }, []);

  // Tastenkürzel
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.target as HTMLElement).closest("input, select, textarea")) return;
      const v = videoRef.current;
      if (!v) return;
      if (e.code === "Space") {
        e.preventDefault();
        togglePlay();
      } else if (e.key === "i" || e.key === "I") setStart();
      else if (e.key === "o" || e.key === "O") setEnd();
      else if (e.key === "ArrowLeft") seek(v.currentTime - (e.shiftKey ? 5 : 1 / 30));
      else if (e.key === "ArrowRight") seek(v.currentTime + (e.shiftKey ? 5 : 1 / 30));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [togglePlay, setStart, setEnd, seek]);

  const updateMix = (i: number, patch: Partial<TrackMix>) => setMix((m) => m.map((x, j) => (j === i ? { ...x, ...patch } : x)));

  return (
    <div className="editor">
      <div className="editor-top">
        <div className="video-wrap" onClick={togglePlay}>
          <video ref={videoRef} src={convertFileSrc(data.preview)} muted playsInline preload="auto" />
          {!playing && (
            <span className="video-play">
              <Play size={28} fill="currentColor" />
            </span>
          )}
          {loadingAudio && <span className="video-note">Lade Tonspuren …</span>}
        </div>
        <ExportPanel data={data} range={range} mix={mix} />
      </div>

      <div className="editor-controls">
        <button className="icon-btn" title="Zum Anfang der Auswahl" onClick={() => seek(range[0])}>
          <SkipBack size={16} />
        </button>
        <button className="play-main" title="Abspielen / Pause (Leertaste)" onClick={togglePlay}>
          {playing ? <Pause size={18} fill="currentColor" /> : <Play size={18} fill="currentColor" />}
        </button>
        <span className="tc">
          {fmt(time, true)} <span className="muted">/ {fmt(data.duration)}</span>
        </span>
        <div className="spacer" />
        <button className="btn btn-small" onClick={setStart} title="Taste I">
          Start hier
        </button>
        <button className="btn btn-small" onClick={setEnd} title="Taste O">
          Ende hier
        </button>
        <button className="icon-btn" title="Auswahl zurücksetzen" onClick={() => setRange([0, data.duration])}>
          <RotateCcw size={15} />
        </button>
        <span className="sel-info">
          Auswahl: {fmt(range[0], true)} – {fmt(range[1], true)} · <b>{(range[1] - range[0]).toFixed(1)} s</b>
        </span>
      </div>

      <Timeline
        duration={data.duration}
        time={time}
        range={range}
        setRange={setRange}
        seek={seek}
        tracks={data.tracks.map((t, i) => ({ title: t.title, peaks: peaks[i], mix: mix[i], color: TRACK_COLORS[i % TRACK_COLORS.length] }))}
        updateMix={updateMix}
      />
      <p className="editor-hint muted small">
        Leertaste = Abspielen · I / O = Start / Ende setzen · ← → = Bild für Bild (mit Umschalt: 5 s) · Griffe an der Zeitleiste ziehen
      </p>
    </div>
  );
}

/* ---------------- Zeitleiste mit Tonspuren ---------------- */

interface LaneData {
  title: string;
  peaks?: Float32Array;
  mix: TrackMix;
  color: string;
}

function Timeline({
  duration,
  time,
  range,
  setRange,
  seek,
  tracks,
  updateMix,
}: {
  duration: number;
  time: number;
  range: [number, number];
  setRange: (r: [number, number]) => void;
  seek: (t: number) => void;
  tracks: LaneData[];
  updateMix: (i: number, p: Partial<TrackMix>) => void;
}) {
  const areaRef = useRef<HTMLDivElement>(null);
  const pct = (t: number) => `${(t / duration) * 100}%`;

  const timeAt = (clientX: number) => {
    const r = areaRef.current!.getBoundingClientRect();
    return Math.max(0, Math.min(duration, ((clientX - r.left) / r.width) * duration));
  };

  const drag = (which: "start" | "end" | "seek") => (e: React.PointerEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const move = (ev: PointerEvent) => {
      const t = timeAt(ev.clientX);
      if (which === "seek") seek(t);
      else if (which === "start") setRange([Math.min(t, range[1] - 0.5), range[1]]);
      else setRange([range[0], Math.max(t, range[0] + 0.5)]);
      if (which !== "seek") seek(t);
    };
    move(e.nativeEvent);
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  const ticks = useMemo(() => {
    const step = duration > 90 ? 10 : duration > 40 ? 5 : duration > 15 ? 2 : 1;
    const out: number[] = [];
    for (let t = 0; t <= duration; t += step) out.push(t);
    return out;
  }, [duration]);

  return (
    <div className="timeline">
      <div className="tl-row tl-ruler-row">
        <div className="tl-side" />
        <div className="tl-area" ref={areaRef} onPointerDown={drag("seek")}>
          {ticks.map((t) => (
            <span key={t} className="tl-tick" style={{ left: pct(t) }}>
              {fmt(t)}
            </span>
          ))}
        </div>
      </div>
      {tracks.map((t, i) => (
        <div className="tl-row" key={i}>
          <TrackControls lane={t} onChange={(p) => updateMix(i, p)} />
          <div className="tl-area lane" onPointerDown={drag("seek")}>
            <Waveform peaks={t.peaks} color={t.mix.muted ? "#4a4d53" : t.color} range={range} duration={duration} />
          </div>
        </div>
      ))}
      {/* Auswahl, Griffe und Abspielposition liegen über allen Spuren */}
      <div className="tl-overlay">
        <div className="tl-side" />
        <div className="tl-area">
          <div className="tl-dim" style={{ left: 0, width: pct(range[0]) }} />
          <div className="tl-dim" style={{ left: pct(range[1]), right: 0 }} />
          <div className="tl-sel" style={{ left: pct(range[0]), width: pct(range[1] - range[0]) }} />
          <div className="tl-handle start" style={{ left: pct(range[0]) }} onPointerDown={drag("start")} title="Start ziehen" />
          <div className="tl-handle end" style={{ left: pct(range[1]) }} onPointerDown={drag("end")} title="Ende ziehen" />
          <div className="tl-playhead" style={{ left: pct(time) }} />
        </div>
      </div>
    </div>
  );
}

function TrackControls({ lane, onChange }: { lane: LaneData; onChange: (p: Partial<TrackMix>) => void }) {
  const m = lane.mix;
  return (
    <div className="tl-side track-ctrl">
      <div className="tc-head">
        <span className="tc-color" style={{ background: lane.color }} />
        <span className="tc-name">{lane.title}</span>
        <button className={"icon-btn mute" + (m.muted ? " on" : "")} title={m.muted ? "Ton an" : "Stumm"} onClick={() => onChange({ muted: !m.muted })}>
          {m.muted ? <VolumeX size={15} /> : <Volume2 size={15} />}
        </button>
      </div>
      <MiniSlider label="Laut" value={m.volume} min={0} max={2} step={0.01} display={`${Math.round(m.volume * 100)} %`} onChange={(v) => onChange({ volume: v })} reset={1} />
      <div className="tc-eq">
        <MiniSlider label="Bass" value={m.bass} min={-12} max={12} step={0.5} display={`${m.bass > 0 ? "+" : ""}${m.bass} dB`} onChange={(v) => onChange({ bass: v })} reset={0} />
        <MiniSlider label="Höhen" value={m.treble} min={-12} max={12} step={0.5} display={`${m.treble > 0 ? "+" : ""}${m.treble} dB`} onChange={(v) => onChange({ treble: v })} reset={0} />
      </div>
    </div>
  );
}

function MiniSlider({
  label,
  value,
  min,
  max,
  step,
  display,
  onChange,
  reset,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  display: string;
  onChange: (v: number) => void;
  reset: number;
}) {
  const pct = ((value - min) / (max - min)) * 100;
  return (
    <label className="mini-slider" title="Doppelklick = zurücksetzen" onDoubleClick={() => onChange(reset)}>
      <span className="ms-label">{label}</span>
      <input
        type="range"
        className="slider"
        min={min}
        max={max}
        step={step}
        value={value}
        style={{ ["--pct" as string]: `${pct}%` }}
        onChange={(e) => onChange(Number(e.target.value))}
      />
      <span className="ms-val">{display}</span>
    </label>
  );
}

function Waveform({ peaks, color, range, duration }: { peaks?: Float32Array; color: string; range: [number, number]; duration: number }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });

  useEffect(() => {
    const el = ref.current?.parentElement;
    if (!el) return;
    const ro = new ResizeObserver(() => setSize({ w: el.clientWidth, h: el.clientHeight }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  useEffect(() => {
    const c = ref.current;
    if (!c || !size.w) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = size.w * dpr;
    c.height = size.h * dpr;
    const g = c.getContext("2d")!;
    g.clearRect(0, 0, c.width, c.height);
    if (!peaks) return;
    const mid = c.height / 2;
    const bars = Math.floor(c.width / (3 * dpr));
    const barW = 2 * dpr;
    for (let x = 0; x < bars; x++) {
      const i = Math.floor((x / bars) * peaks.length);
      const v = Math.min(1, Math.sqrt(peaks[i]) * 1.05); // Wurzel: leise Stellen sichtbarer
      const h = Math.max(dpr, v * (mid - 2 * dpr));
      const t = (x / bars) * duration;
      g.fillStyle = t >= range[0] && t <= range[1] ? color : "#3a3d42";
      g.fillRect(x * 3 * dpr, mid - h, barW, h * 2);
    }
  }, [peaks, color, range, duration, size]);

  return <canvas ref={ref} className="waveform" style={{ width: size.w, height: size.h }} />;
}

/* ---------------- Export ---------------- */

function ExportPanel({ data, range, mix }: { data: EditorData; range: [number, number]; mix: TrackMix[] }) {
  const [name, setName] = useState(`${data.name} (bearbeitet)`);
  const [format, setFormat] = useState<"mp4" | "mkv">("mp4");
  const [quality, setQuality] = useState("high");
  const [progress, setProgress] = useState<number | null>(null);
  const [done, setDone] = useState<{ path: string; size: number } | null>(null);

  useEffect(() => {
    const a = listen<number>("export-progress", (e) => setProgress(e.payload));
    const b = listen<{ path: string; size: number }>("export-done", (e) => {
      setDone(e.payload);
      setProgress(null);
      toast("Export fertig");
    });
    const c = listen<string>("export-error", (e) => {
      setProgress(null);
      toast(e.payload, "error");
    });
    return () => {
      [a, b, c].forEach((p) => p.then((f) => f()));
    };
  }, []);

  const start = async () => {
    setDone(null);
    setProgress(0);
    try {
      await invoke("editor_export", {
        req: { path: data.path, start: range[0], end: range[1], format, quality, tracks: mix, name },
      });
    } catch (e) {
      setProgress(null);
      toast(String(e), "error");
    }
  };

  return (
    <aside className="export-panel">
      <h3>Exportieren</h3>
      <label className="field">
        <span>Dateiname</span>
        <input className="input" value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <div className="field">
        <span>Format</span>
        <button className={"choice" + (format === "mp4" ? " on" : "")} onClick={() => setFormat("mp4")}>
          <b>MP4 · zum Teilen</b>
          <small>Tonspuren nach deinen Reglern zusammengemischt</small>
        </button>
        <button className={"choice" + (format === "mkv" ? " on" : "")} onClick={() => setFormat("mkv")}>
          <b>MKV · Spuren getrennt</b>
          <small>Für spätere Bearbeitung, Regler werden je Spur angewendet</small>
        </button>
      </div>
      <label className="field">
        <span>Qualität</span>
        <select className="select" value={quality} onChange={(e) => setQuality(e.target.value)}>
          <option value="original">Original (schnell, Schnitt auf ±2 s genau)</option>
          <option value="high">Hoch</option>
          <option value="medium">Mittel</option>
          <option value="low">Niedrig (kleine Datei)</option>
        </select>
      </label>
      <div className="export-sum muted small">
        Länge {(range[1] - range[0]).toFixed(1)} s · {data.width}×{data.height}
      </div>
      {progress !== null ? (
        <div className="export-progress">
          <div className="bar">
            <div style={{ width: `${progress}%` }} />
          </div>
          <div className="row-between">
            <span className="small">{Math.round(progress)} %</span>
            <button className="link" onClick={() => invoke("editor_cancel_export")}>
              Abbrechen
            </button>
          </div>
        </div>
      ) : (
        <button className="btn btn-primary btn-wide" onClick={start}>
          <Download size={15} /> Exportieren
        </button>
      )}
      {done && (
        <div className="export-done">
          <div className="small">Gespeichert · {formatSize(done.size)}</div>
          <button className="btn btn-small" onClick={() => revealItemInDir(done.path)}>
            Im Explorer zeigen
          </button>
        </div>
      )}
    </aside>
  );
}
