import { useEffect, useState, type ReactNode } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { FolderOpen } from "lucide-react";
import { Toggle } from "../../components/Toggle";
import { HotkeyInput } from "../../components/HotkeyInput";
import { formatSize, replay, useRecentClips, useReplay, type AudioDevice, type Monitor, type RecStatus } from "../../lib/replay";
import { useSettings } from "../../lib/useSettings";
import { clips as clipsApi, useClips } from "../../lib/clips";
import { ClipThumb, Gallery } from "./Gallery";

function statusText(s: RecStatus) {
  if (s.starting) return "Startet …";
  if (s.saving) return "Speichert Clip …";
  if (s.running) return `Aufnahme läuft · letzte ${s.seconds || "…"} s`;
  return "Replay-Puffer aus";
}

/* ---------------- Kachel ---------------- */

export function ClipsTile() {
  const s = useReplay();
  const { settings } = useSettings();
  if (!s) return null;
  return (
    <div className="tile-stack" onClick={(e) => e.stopPropagation()}>
      <div className="status-line">
        <span className={"dot" + (s.running ? " rec" : s.error ? " err" : "")} />
        <span className="grow">{statusText(s)}</span>
        <Toggle checked={s.running || s.starting} disabled={s.starting} onChange={(v) => replay.setEnabled(v)} />
      </div>
      <div className="kv">
        <span>Clip speichern</span>
        <kbd>{settings?.clipHotkey || "–"}</kbd>
      </div>
      {s.error && !s.running && <p className="tile-error">{s.error}</p>}
      <RecentStrip />
      <div className="tile-actions">
        <button className="btn btn-small" disabled={!s.running || s.saving} onClick={() => replay.save()}>
          {s.saving ? "Speichert …" : "Clip speichern"}
        </button>
        <button className="btn btn-small" onClick={() => replay.openFolder()}>
          Ordner
        </button>
      </div>
    </div>
  );
}

function RecentStrip() {
  const list = useClips();
  const recent = (list ?? []).filter((c) => !c.exported).slice(0, 3);
  if (!recent.length) return <p className="tile-note">Noch keine Clips gespeichert.</p>;
  return (
    <div className="recent-strip">
      {recent.map((c) => (
        <button key={c.path} className="recent-clip" title={`${c.game} bearbeiten`} onClick={() => clipsApi.openEditor(c.path)}>
          <ClipThumb clip={c} compact />
        </button>
      ))}
    </div>
  );
}

/* ---------------- Große Ansicht ---------------- */

export function ClipsPanel() {
  const [tab, setTab] = useState<"gallery" | "status" | "settings">("gallery");
  return (
    <div className="clips-panel">
      <div className="segmented">
        <button className={tab === "gallery" ? "on" : ""} onClick={() => setTab("gallery")}>
          Galerie
        </button>
        <button className={tab === "status" ? "on" : ""} onClick={() => setTab("status")}>
          Aufnahme
        </button>
        <button className={tab === "settings" ? "on" : ""} onClick={() => setTab("settings")}>
          Einstellungen
        </button>
      </div>
      {tab === "gallery" ? <Gallery /> : tab === "status" ? <StatusTab /> : <SettingsTab />}
    </div>
  );
}

function Meter({ level }: { level: number }) {
  // Pegel logarithmisch darstellen, damit leise Töne sichtbar sind
  const db = level > 0 ? 20 * Math.log10(level / 1000) : -60;
  const pct = Math.max(0, Math.min(100, ((db + 60) / 60) * 100));
  return (
    <div className="meter">
      <div className="meter-fill" style={{ width: `${pct}%` }} />
    </div>
  );
}

function StatusTab() {
  const s = useReplay();
  const clips = useRecentClips();
  const { settings } = useSettings();
  if (!s) return null;

  return (
    <div className="clips-status">
      <div className="rec-head">
        <span className={"dot big" + (s.running ? " rec" : "")} />
        <div className="grow">
          <div className="np-title">{statusText(s)}</div>
          <div className="muted small">
            {s.running
              ? `Puffer: ${Math.floor(s.buffered)} von ${s.seconds} s · Speichern mit ${settings?.clipHotkey || "–"}`
              : "Schalte den Replay-Puffer ein, damit GameHub im Hintergrund aufnimmt."}
          </div>
        </div>
        <Toggle checked={s.running || s.starting} disabled={s.starting} onChange={(v) => replay.setEnabled(v)} />
        <button className="btn btn-primary" disabled={!s.running || s.saving} onClick={() => replay.save()}>
          {s.saving ? "Speichert …" : "Clip speichern"}
        </button>
      </div>

      {s.error && <div className="alert">{s.error}</div>}
      {s.warning && <div className="alert warn">{s.warning}</div>}

      {s.running && (
        <>
          <div className="stat-grid">
            <Stat label="Encoder" value={`${s.encoderLabel}${s.gpuConvert ? " · GPU-Umwandlung" : ""}`} warn={s.encoder === "x264"} />
            <Stat label="Monitor" value={s.monitor} />
            <Stat label="Auflösung" value={`${s.resolution} · ${s.fpsTarget} FPS`} />
            <Stat label="Tatsächliche FPS" value={s.fps ? s.fps.toFixed(0) : "…"} warn={s.fps > 0 && s.fps < s.fpsTarget * 0.9} />
            <Stat label="CPU FFmpeg" value={`${s.cpuFfmpeg.toFixed(1)} %`} warn={s.cpuFfmpeg > 15} />
            <Stat label="CPU GameHub" value={`${s.cpuApp.toFixed(1)} %`} warn={s.cpuApp > 10} />
          </div>

          <h3 className="sub-head">Tonspuren</h3>
          <div className="rows">
            {s.tracks.map((t) => (
              <div className="row" key={t.name}>
                <div className="row-text">
                  <div className="row-label">{t.name}</div>
                  <div className={"row-hint" + (t.ok ? "" : " bad")}>{t.state}</div>
                </div>
                <Meter level={t.level} />
              </div>
            ))}
          </div>
          {!s.processLoopback && (
            <p className="muted small">
              Dein Windows ist zu alt, um Discord getrennt aufzunehmen (nötig: Windows 11 oder Windows 10 Build 20348). Discord ist dann im
              PC-Ton enthalten.
            </p>
          )}
        </>
      )}

      {clips.length > 0 && (
        <>
          <h3 className="sub-head">In dieser Sitzung gespeichert</h3>
          <div className="rows">
            {clips.map((c) => (
              <div className="row" key={c.path}>
                <div className="row-text">
                  <div className="row-label">{c.game}</div>
                  <div className="row-hint">
                    {c.name} · {Math.round(c.seconds)} s · {formatSize(c.size)}
                  </div>
                </div>
                <button className="btn btn-small" onClick={() => revealItemInDir(c.path)}>
                  Im Explorer zeigen
                </button>
              </div>
            ))}
          </div>
        </>
      )}
      <div>
        <button className="btn" onClick={() => replay.openFolder()}>
          <FolderOpen size={14} /> Clip-Ordner öffnen
        </button>
      </div>
    </div>
  );
}

function Stat({ label, value, warn }: { label: string; value: string; warn?: boolean }) {
  return (
    <div className="stat">
      <div className="stat-label">{label}</div>
      <div className={"stat-value" + (warn ? " warn" : "")} title={value}>
        {value}
      </div>
    </div>
  );
}

function SettingsTab() {
  const { settings: s, update } = useSettings();
  const [monitors, setMonitors] = useState<Monitor[]>([]);
  const [mics, setMics] = useState<AudioDevice[]>([]);
  const [outputs, setOutputs] = useState<AudioDevice[]>([]);
  const [folder, setFolder] = useState("");

  useEffect(() => {
    replay.monitors().then(setMonitors);
    replay.micDevices().then(setMics);
    replay.outputDevices().then(setOutputs);
    replay.folderPath().then(setFolder);
  }, []);
  useEffect(() => {
    replay.folderPath().then(setFolder);
  }, [s?.clipFolder]);

  if (!s) return null;

  const chooseFolder = async () => {
    const dir = await open({ directory: true, multiple: false, title: "Clip-Ordner wählen" });
    if (dir) await update({ clipFolder: dir });
  };

  return (
    <div className="settings">
      <p className="muted small">Änderungen gelten sofort. Läuft die Aufnahme, startet sie kurz neu.</p>
      <Section title="Aufnahme">
        <Row label="Länge des Puffers" hint="So viele Sekunden landen im Clip.">
          <div className="range-row">
            <input
              type="range"
              className="slider wide"
              min={15}
              max={120}
              step={5}
              value={s.replaySeconds}
              style={{ ["--pct" as string]: `${((s.replaySeconds - 15) / 105) * 100}%` }}
              onChange={(e) => update({ replaySeconds: Number(e.target.value) })}
            />
            <span className="range-val">{s.replaySeconds} s</span>
          </div>
        </Row>
        <Row label="Clip speichern" hint="Tastenkombination, die überall funktioniert (auch im Spiel).">
          <HotkeyInput value={s.clipHotkey} onChange={(v) => update({ clipHotkey: v })} />
        </Row>
        <Row label="Monitor">
          <select className="select" value={s.captureMonitor} onChange={(e) => update({ captureMonitor: e.target.value })}>
            <option value="">Hauptmonitor</option>
            {monitors.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name} · {m.width}×{m.height}
                {m.primary ? " (Haupt)" : ""}
              </option>
            ))}
          </select>
        </Row>
        <Row label="Bilder pro Sekunde">
          <div className="segmented">
            {[30, 60].map((f) => (
              <button key={f} className={s.captureFps === f ? "on" : ""} onClick={() => update({ captureFps: f })}>
                {f}
              </button>
            ))}
          </div>
        </Row>
        <Row label="Auflösung" hint="Original ist am sparsamsten. Verkleinern kostet etwas Prozessorleistung.">
          <select className="select" value={s.captureResolution} onChange={(e) => update({ captureResolution: e.target.value })}>
            <option value="native">Original</option>
            <option value="1440">1440p</option>
            <option value="1080">1080p</option>
            <option value="720">720p</option>
          </select>
        </Row>
        <Row label="Qualität" hint="Höher = schärfer, aber größere Dateien.">
          <div className="segmented">
            {(
              [
                ["high", "Hoch"],
                ["medium", "Mittel"],
                ["low", "Niedrig"],
              ] as const
            ).map(([v, l]) => (
              <button key={v} className={s.captureQuality === v ? "on" : ""} onClick={() => update({ captureQuality: v })}>
                {l}
              </button>
            ))}
          </div>
        </Row>
        <Row label="Video-Encoder" hint="Automatisch wählt passend zur Grafikkarte des Monitors.">
          <select className="select" value={s.videoEncoder || "auto"} onChange={(e) => update({ videoEncoder: e.target.value as never })}>
            <option value="auto">Automatisch</option>
            <option value="nvenc">NVENC (Nvidia)</option>
            <option value="amf">AMF (AMD)</option>
            <option value="qsv">Quick Sync (Intel)</option>
            <option value="x264">x264 (Prozessor)</option>
          </select>
        </Row>
      </Section>

      <Section title="Ton im Clip">
        <Row label="Mikrofon" hint="Eingabe: deine Stimme als eigene Spur.">
          <div className="ctrl-pair">
            <select className="select" value={s.micDevice} disabled={!s.micEnabled} onChange={(e) => update({ micDevice: e.target.value })}>
              <option value="">Windows-Standard</option>
              {mics.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
            </select>
            <Toggle checked={s.micEnabled} onChange={(v) => update({ micEnabled: v })} />
          </div>
        </Row>
        <Row label="Discord" hint="Stimmen aus Discord als eigene Spur.">
          <Toggle checked={s.recordDiscord} onChange={(v) => update({ recordDiscord: v })} />
        </Row>
        <Row
          label="PC-Ton"
          hint={
            s.outputDevice
              ? "Ausgabe: nur dieses Gerät. Discord kann hier nicht herausgefiltert werden."
              : "Ausgabe: Spiel, Musik und alles andere – ohne Discord."
          }
        >
          <div className="ctrl-pair">
            <select className="select" value={s.outputDevice} disabled={!s.recordSystem} onChange={(e) => update({ outputDevice: e.target.value })}>
              <option value="">Windows-Standard</option>
              {outputs.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
            </select>
            <Toggle checked={s.recordSystem} onChange={(v) => update({ recordSystem: v })} />
          </div>
        </Row>
        <Row label="Ton-Versatz" hint="Falls Bild und Ton im Clip nicht ganz zusammenpassen. Positiv = Ton später.">
          <div className="range-row">
            <input
              className="input num"
              type="number"
              step={10}
              value={s.avOffsetMs}
              onChange={(e) => update({ avOffsetMs: Math.max(-1000, Math.min(1000, Number(e.target.value) || 0)) })}
            />
            <span className="range-val">ms</span>
          </div>
        </Row>
      </Section>

      <Section title="Speichern">
        <Row label="Clip-Ordner" hint={folder}>
          <button className="btn" onClick={chooseFolder}>
            Ändern
          </button>
        </Row>
        <Row label="Ton beim Speichern">
          <Toggle checked={s.clipSound} onChange={(v) => update({ clipSound: v })} />
        </Row>
        <Row label="Benachrichtigung beim Speichern" hint="Wird im Vollbild von Windows eventuell unterdrückt.">
          <Toggle checked={s.clipNotification} onChange={(v) => update({ clipNotification: v })} />
        </Row>
      </Section>
    </div>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="section">
      <div className="section-head">
        <h2>{title}</h2>
      </div>
      <div className="rows">{children}</div>
    </section>
  );
}

function Row({ label, hint, children }: { label: string; hint?: string; children?: ReactNode }) {
  return (
    <div className="row">
      <div className="row-text">
        <div className="row-label">{label}</div>
        {hint && <div className="row-hint">{hint}</div>}
      </div>
      <div className="row-control">{children}</div>
    </div>
  );
}
