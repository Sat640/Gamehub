import { openUrl } from "@tauri-apps/plugin-opener";
import { startDiscord, useDiscord } from "../../lib/discord";

export function DiscordTile() {
  const d = useDiscord();
  if (!d) return null;
  return (
    <div className="tile-discord">
      <div className={"discord-state" + (d.running ? " online" : "")}>
        <span className="discord-dot" />
        <div>
          <div className="discord-label">{d.running ? "Online" : d.installed ? "Offline" : "Nicht installiert"}</div>
          <div className="tile-note">{d.running ? d.variant : "Discord läuft nicht"}</div>
        </div>
      </div>
      {d.installed && (
        <div>
          <button
            className={"btn" + (d.running ? "" : " btn-primary")}
            onClick={(e) => {
              e.stopPropagation();
              startDiscord(d.running);
            }}
          >
            {d.running ? "Öffnen" : "Discord starten"}
          </button>
        </div>
      )}
    </div>
  );
}

export function DiscordPanel() {
  const d = useDiscord();
  if (!d) return null;
  return (
    <div className="discord-panel">
      <div className="discord-status">
        <span className={"dot big" + (d.running ? " on" : "")} />
        <div>
          <div className="np-title">{d.running ? `${d.variant} läuft` : d.installed ? "Discord läuft nicht" : "Discord ist nicht installiert"}</div>
          <div className="muted small">Der Status wird alle 3 Sekunden geprüft.</div>
        </div>
        <div className="spacer" />
        {d.installed ? (
          <button className={"btn" + (d.running ? "" : " btn-primary")} onClick={() => startDiscord(d.running)}>
            {d.running ? "Discord öffnen" : "Discord starten"}
          </button>
        ) : (
          <button className="btn" onClick={() => openUrl("https://discord.com/download")}>
            Download-Seite öffnen
          </button>
        )}
      </div>
      <p className="muted small">
        Discord läuft als eigenes Programm und wird nicht in GameHub eingebettet. Beim Clipping (Etappe 4) nimmt GameHub den Ton von
        Discord als eigene Tonspur auf.
      </p>
    </div>
  );
}
