import { convertFileSrc } from "@tauri-apps/api/core";
import { Music2, Pause, Play, SkipBack, SkipForward, Volume1, Volume2, VolumeX } from "lucide-react";
import { formatTime, type NowPlaying } from "../../lib/music";

export function Cover({ src, isUrl, size }: { src: string | null; isUrl?: boolean; size: number }) {
  return (
    <div className="music-cover" style={{ width: size, height: size }}>
      {src ? (
        <img src={isUrl ? src : convertFileSrc(src)} alt="" draggable={false} />
      ) : (
        <Music2 size={Math.round(size / 3)} strokeWidth={1.5} />
      )}
    </div>
  );
}

export function Transport({ np, size = 15 }: { np: NowPlaying; size?: number }) {
  return (
    <div className="transport" onClick={(e) => e.stopPropagation()}>
      <button className="icon-btn" title="Zurück" onClick={np.prev}>
        <SkipBack size={size} />
      </button>
      <button className="icon-btn play-toggle" title={np.playing ? "Pause" : "Abspielen"} onClick={np.toggle}>
        {np.playing ? <Pause size={size + 1} fill="currentColor" /> : <Play size={size + 1} fill="currentColor" />}
      </button>
      <button className="icon-btn" title="Weiter" onClick={np.next}>
        <SkipForward size={size} />
      </button>
    </div>
  );
}

/** Fortschrittsbalken; klickbar, wenn `onSeek` gesetzt ist */
export function Progress({
  position,
  duration,
  onSeek,
  showTimes = true,
}: {
  position: number;
  duration: number;
  onSeek?: ((s: number) => void) | null;
  showTimes?: boolean;
}) {
  const pct = duration > 0 ? Math.min(100, (position / duration) * 100) : 0;
  return (
    <div className="progress" onClick={(e) => e.stopPropagation()}>
      {showTimes && <span className="time">{formatTime(position)}</span>}
      <div
        className={"progress-track" + (onSeek ? " seekable" : "")}
        onMouseDown={(e) => {
          if (!onSeek || duration <= 0) return;
          const r = e.currentTarget.getBoundingClientRect();
          onSeek(((e.clientX - r.left) / r.width) * duration);
        }}
      >
        <div className="progress-fill" style={{ width: `${pct}%` }} />
      </div>
      {showTimes && <span className="time">{formatTime(duration)}</span>}
    </div>
  );
}

export function VolumeSlider({ value, onChange }: { value: number; onChange: (v: number) => void }) {
  const Icon = value === 0 ? VolumeX : value < 0.5 ? Volume1 : Volume2;
  return (
    <div className="volume" onClick={(e) => e.stopPropagation()}>
      <button className="icon-btn" title={value === 0 ? "Ton an" : "Stumm"} onClick={() => onChange(value === 0 ? 0.5 : 0)}>
        <Icon size={15} />
      </button>
      <input
        type="range"
        className="slider"
        min={0}
        max={1}
        step={0.01}
        value={value}
        style={{ ["--pct" as string]: `${value * 100}%` }}
        onChange={(e) => onChange(Number(e.target.value))}
      />
    </div>
  );
}
