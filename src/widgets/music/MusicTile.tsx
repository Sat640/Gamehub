import { useNowPlaying } from "../../lib/music";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Cover, Progress, Transport } from "./parts";

export function MusicTile() {
  const np = useNowPlaying();

  if (!np) {
    return (
      <div className="tile-music">
        <Cover src={null} size={96} />
        <div className="music-meta">
          <div className="music-title">Nichts wird abgespielt</div>
          <div className="tile-note">Klick hier für deine Musik: lokaler Ordner, Spotify oder YouTube Music.</div>
        </div>
      </div>
    );
  }

  const ambient = np.cover ? (np.coverIsUrl ? np.cover : convertFileSrc(np.cover)) : null;
  return (
    <div className="tile-music">
      {ambient && <div className="ambient" style={{ backgroundImage: `url("${ambient}")` }} />}
      <Cover src={np.cover} isUrl={np.coverIsUrl} size={96} />
      <div className="music-meta">
        <div className="music-title" title={np.title}>
          {np.title}
        </div>
        <div className="music-artist">{np.artist}</div>
        <div className="music-source">
          {np.playing && <span className="eq-bars"><i /><i /><i /></span>}
          {np.source === "spotify" ? "Spotify" : np.source === "youtube" ? "YouTube Music" : np.source === "system" ? "Windows-Medien" : "Lokal"}
        </div>
        <div className="music-bottom">
          <Transport np={np} />
          <Progress position={np.position} duration={np.duration} onSeek={np.seek} showTimes={false} />
        </div>
      </div>
    </div>
  );
}
