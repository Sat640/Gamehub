import { useEffect, useMemo, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { FolderOpen, RefreshCw, Search } from "lucide-react";
import { api } from "../../lib/api";
import { formatTime, local, spotify, useLocalPlayer, usePlaylist, useSpotify, type NowPlaying } from "../../lib/music";
import { toast } from "../../lib/toast";
import { Cover, Progress, Transport, VolumeSlider } from "./parts";

type Tab = "local" | "spotify";

export function MusicPanel() {
  const [tab, setTab] = useState<Tab>("local");
  return (
    <div className="music-panel">
      <div className="segmented">
        <button className={tab === "local" ? "on" : ""} onClick={() => setTab("local")}>
          Lokale Musik
        </button>
        <button className={tab === "spotify" ? "on" : ""} onClick={() => setTab("spotify")}>
          Spotify
        </button>
      </div>
      {tab === "local" ? <LocalTab /> : <SpotifyTab />}
    </div>
  );
}

/* ---------------- Lokal ---------------- */

function LocalTab() {
  const state = useLocalPlayer();
  const tracks = usePlaylist();
  const [folder, setFolder] = useState("");
  const [query, setQuery] = useState("");

  useEffect(() => {
    api.getSettings().then((s) => setFolder(s.musicFolder));
  }, [state?.trackCount]);

  const chooseFolder = async () => {
    const dir = await open({ directory: true, multiple: false, title: "Musikordner wählen" });
    if (dir) {
      setFolder(dir);
      await local.setFolder(dir);
    }
  };

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return tracks
      .map((t, i) => ({ t, i }))
      .filter(({ t }) => !q || `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(q));
  }, [tracks, query]);

  if (!state) return null;

  const np: NowPlaying | null = state.track
    ? {
        source: "local",
        title: state.track.title,
        artist: state.track.artist,
        cover: state.cover,
        coverIsUrl: false,
        playing: state.playing,
        position: state.position,
        duration: state.duration,
        volume: state.volume,
        toggle: local.toggle,
        next: local.next,
        prev: local.prev,
        seek: local.seek,
        setVolume: local.volume,
      }
    : null;

  return (
    <div className="local-tab">
      <div className="toolbar">
        <div className="folder-path" title={folder}>
          {folder || "Kein Musikordner gewählt"}
        </div>
        <button className="icon-btn" title="Neu einlesen" onClick={local.rescan} disabled={!folder || state.scanning}>
          <RefreshCw size={15} className={state.scanning ? "spin" : ""} />
        </button>
        <button className="btn" onClick={chooseFolder}>
          <FolderOpen size={14} /> Ordner wählen
        </button>
      </div>

      {state.error && <div className="alert">{state.error}</div>}

      <div className="now-playing">
        <Cover src={state.cover} size={72} />
        <div className="np-main">
          <div className="np-title">{state.track?.title ?? "Kein Lied ausgewählt"}</div>
          <div className="np-artist">
            {state.track ? [state.track.artist, state.track.album].filter(Boolean).join(" · ") : `${tracks.length} Lieder im Ordner`}
          </div>
          <div className="np-controls">
            <Transport
              np={
                np ?? {
                  ...({} as NowPlaying),
                  playing: false,
                  toggle: local.toggle,
                  next: local.next,
                  prev: local.prev,
                }
              }
            />
            <Progress position={state.position} duration={state.duration} onSeek={np ? local.seek : null} />
            <VolumeSlider value={state.volume} onChange={local.volume} />
          </div>
        </div>
      </div>

      {tracks.length > 0 && (
        <label className="search">
          <Search size={14} />
          <input className="input" placeholder="Playlist durchsuchen" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
      )}

      {state.scanning && <p className="muted">Lese Musikordner …</p>}
      {!state.scanning && folder && tracks.length === 0 && (
        <div className="empty">In diesem Ordner wurden keine mp3-, flac-, ogg- oder wav-Dateien gefunden.</div>
      )}
      {!folder && <div className="empty">Wähle oben deinen Musikordner. Unterordner werden mit eingelesen.</div>}

      <div className="playlist">
        {filtered.slice(0, 1500).map(({ t, i }) => (
          <button key={t.path} className={"pl-row" + (i === state.index ? " active" : "")} onDoubleClick={() => local.play(i)} onClick={() => i !== state.index && local.play(i)}>
            <span className="pl-num">{i === state.index && state.playing ? "▶" : i + 1}</span>
            <span className="pl-title">{t.title}</span>
            <span className="pl-artist">{t.artist}</span>
            <span className="pl-time">{t.duration ? formatTime(t.duration) : ""}</span>
          </button>
        ))}
        {filtered.length > 1500 && <p className="muted">… und {filtered.length - 1500} weitere. Nutze die Suche.</p>}
      </div>
    </div>
  );
}

/* ---------------- Spotify ---------------- */

const REDIRECT_URI = "http://127.0.0.1:43821/callback";

function SpotifyTab() {
  const s = useSpotify();
  const [clientId, setClientId] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [input, setInput] = useState("");

  useEffect(() => {
    api.getSettings().then((st) => {
      setClientId(st.spotifyClientId);
      setInput(st.spotifyClientId);
    });
  }, []);

  const saveClientId = async () => {
    const id = input.trim();
    if (!/^[0-9a-f]{32}$/i.test(id)) {
      toast("Die Client-ID besteht aus 32 Zeichen (0–9, a–f).", "error");
      return;
    }
    try {
      const cur = await api.getSettings();
      await api.saveSettings({ ...cur, spotifyClientId: id });
      if (s?.connected && id !== clientId) await spotify.logout();
      setClientId(id);
      setEditing(false);
    } catch (e) {
      toast(String(e), "error");
    }
  };

  if (!s || clientId === null) return null;

  if (!clientId || editing) {
    return (
      <div className="spotify-setup">
        <p>
          Für die Spotify-Steuerung brauchst du eine eigene, kostenlose „App“ im Spotify Developer Dashboard. Das musst du nur einmal machen.
        </p>
        <ol>
          <li>
            Öffne{" "}
            <button className="link-inline" onClick={() => openUrl("https://developer.spotify.com/dashboard")}>
              developer.spotify.com/dashboard
            </button>{" "}
            und melde dich mit deinem Spotify-Konto an.
          </li>
          <li>
            Klick auf <b>Create app</b>. Name und Beschreibung sind egal (z. B. „GameHub“).
          </li>
          <li>
            Bei <b>Redirect URIs</b> genau das eintragen und auf <b>Add</b> klicken:
            <div className="copy-row">
              <code>{REDIRECT_URI}</code>
              <button
                className="btn btn-small"
                onClick={() => navigator.clipboard.writeText(REDIRECT_URI).then(() => toast("Kopiert"))}
              >
                Kopieren
              </button>
            </div>
          </li>
          <li>
            Bei <b>Which API/SDKs are you planning to use?</b> ein Häkchen bei <b>Web API</b> setzen, den Bedingungen zustimmen, <b>Save</b>.
          </li>
          <li>
            In der App auf <b>Settings</b> gehen, die <b>Client ID</b> kopieren und hier einfügen:
          </li>
        </ol>
        <div className="copy-row">
          <input className="input client-id" placeholder="Client ID (32 Zeichen)" value={input} onChange={(e) => setInput(e.target.value)} />
          <button className="btn btn-primary" onClick={saveClientId}>
            Speichern
          </button>
          {editing && (
            <button className="btn" onClick={() => setEditing(false)}>
              Abbrechen
            </button>
          )}
        </div>
        <p className="muted small">Hinweis: Play/Pause und Weiter funktionieren nur mit Spotify Premium. Den aktuellen Song sehen geht auch ohne.</p>
      </div>
    );
  }

  if (!s.connected) {
    return (
      <div className="spotify-connect">
        {s.error && <div className="alert">{s.error}</div>}
        {s.loggingIn ? (
          <>
            <p>Im Browser hat sich die Spotify-Anmeldung geöffnet. Melde dich dort an und klick auf „Zustimmen“.</p>
            <button className="btn" onClick={() => spotify.cancelLogin()}>
              Abbrechen
            </button>
          </>
        ) : (
          <>
            <p>Verbinde GameHub mit deinem Spotify-Konto.</p>
            <div className="copy-row">
              <button className="btn btn-primary" onClick={spotify.login}>
                Mit Spotify verbinden
              </button>
              <button className="link" onClick={() => setEditing(true)}>
                Client-ID ändern
              </button>
            </div>
          </>
        )}
      </div>
    );
  }

  return (
    <div className="spotify-tab">
      {s.error && <div className="alert">{s.error}</div>}
      {s.title ? (
        <div className="now-playing big">
          <Cover src={s.cover} isUrl size={140} />
          <div className="np-main">
            <div className="np-title">{s.title}</div>
            <div className="np-artist">{[s.artist, s.album].filter(Boolean).join(" · ")}</div>
            {s.device && <div className="music-source">Läuft auf: {s.device}</div>}
            <div className="np-controls">
              <Transport
                np={{
                  ...({} as NowPlaying),
                  playing: s.playing,
                  toggle: () => spotify.control(s.playing ? "pause" : "play"),
                  next: () => spotify.control("next"),
                  prev: () => spotify.control("previous"),
                }}
              />
              <Progress position={s.progressMs / 1000} duration={s.durationMs / 1000} />
            </div>
          </div>
        </div>
      ) : (
        <div className="empty">Auf Spotify läuft gerade nichts. Starte Spotify auf dem PC oder Handy und spiel etwas ab.</div>
      )}
      <div className="spotify-foot">
        <span className="muted small">Mit Spotify verbunden</span>
        <button className="link" onClick={() => spotify.logout()}>
          Trennen
        </button>
      </div>
    </div>
  );
}
