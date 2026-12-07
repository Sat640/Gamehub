import { useNowPlaying } from "../../lib/music";
import { Cover, Progress, Transport } from "./parts";

export function MusicTile() {
  const np = useNowPlaying();

  if (!np) {
    return (
      <div className="tile-music">
        <Cover src={null} size={96} />
        <div className="music-meta">
          <div className="music-title">Nichts wird abgespielt</div>
          <div className="tile-note">Klick hier, um einen Musikordner zu wählen oder Spotify zu verbinden.</div>
        </div>
      </div>
    );
  }

  return (
    <div className="tile-music">
      <Cover src={np.cover} isUrl={np.coverIsUrl} size={96} />
      <div className="music-meta">
        <div className="music-title" title={np.title}>
          {np.title}
        </div>
        <div className="music-artist">{np.artist}</div>
        <div className="music-source">{np.source === "spotify" ? "Spotify" : "Lokal"}</div>
        <div className="music-bottom">
          <Transport np={np} />
          <Progress position={np.position} duration={np.duration} onSeek={np.seek} showTimes={false} />
        </div>
      </div>
    </div>
  );
}
