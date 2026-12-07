import { useNowPlaying } from "../../lib/music";
import { Cover, Progress, Transport, VolumeSlider } from "./parts";

// Leiste unten im Fenster und im Overlay. Erscheint, sobald etwas geladen ist.
export function MiniPlayer({ onOpen }: { onOpen: () => void }) {
  const np = useNowPlaying();
  if (!np) return null;

  return (
    <footer className="mini-player">
      <button className="mini-info" onClick={onOpen} title="Musik öffnen">
        <Cover src={np.cover} isUrl={np.coverIsUrl} size={36} />
        <div className="mini-text">
          <div className="mini-title">{np.title}</div>
          <div className="mini-artist">
            {np.artist}
            {np.source === "spotify" && <span className="mini-src"> · Spotify</span>}
          </div>
        </div>
      </button>
      <div className="mini-center">
        <Transport np={np} />
        <Progress position={np.position} duration={np.duration} onSeek={np.seek} />
      </div>
      <div className="mini-right">{np.volume !== null && np.setVolume && <VolumeSlider value={np.volume} onChange={np.setVolume} />}</div>
    </footer>
  );
}
