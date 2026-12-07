import { useEffect, useState, type ReactNode } from "react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import { api, encoderLabel, type Settings, type SystemInfo } from "../lib/api";
import { Toggle } from "./Toggle";
import { HotkeyInput } from "./HotkeyInput";

export function SettingsView() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [sys, setSys] = useState<SystemInfo | null>(null);
  const [path, setPath] = useState("");
  const [version, setVersion] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const copySystemInfo = async () => {
    if (!sys) return;
    const lines = [
      `Windows: ${sys.osName} (Build ${sys.osBuildFull})`,
      ...sys.gpus.map((g) => `Grafik: ${g.name} (${g.vendor}, ${g.vramMb} MB)`),
      `Encoder: ${sys.recommendedEncoder}`,
      `Process Loopback: ${sys.processLoopbackSupported ? "ja" : "nein"}`,
    ];
    await navigator.clipboard.writeText(lines.join("\n"));
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };

  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => setError(String(e)));
    api.getSystemInfo().then(setSys).catch(() => {});
    api.getSettingsPath().then(setPath);
    getVersion().then(setVersion);
  }, []);

  // Jede Änderung wird sofort gespeichert
  const update = async (patch: Partial<Settings>) => {
    if (!settings) return;
    const prev = settings;
    const next = { ...settings, ...patch };
    setSettings(next);
    setError(null);
    try {
      setSettings(await api.saveSettings(next));
    } catch (e) {
      setSettings(prev);
      setError(String(e));
    }
  };

  if (!settings) {
    return <div className="settings">{error && <div className="alert">{error}</div>}</div>;
  }

  return (
    <div className="settings">
      {error && <div className="alert">{error}</div>}

      <Section title="Overlay">
        <Row
          label="Overlay öffnen"
          hint="Zeigt die Übersicht über dem Spiel. Klappt bei Spielen im Fenster- oder randlosen Modus, nicht bei exklusivem Vollbild."
        >
          <HotkeyInput value={settings.overlayHotkey} onChange={(v) => update({ overlayHotkey: v })} />
        </Row>
      </Section>

      <Section title="Start">
        <Row label="Mit Windows starten" hint="GameHub startet automatisch, wenn du dich anmeldest.">
          <Toggle checked={settings.autostart} onChange={(v) => update({ autostart: v })} />
        </Row>
        <Row
          label="Minimiert starten"
          hint="Beim automatischen Start nur das Symbol im Infobereich zeigen, kein Fenster."
        >
          <Toggle
            checked={settings.startMinimized}
            disabled={!settings.autostart}
            onChange={(v) => update({ startMinimized: v })}
          />
        </Row>
        <Row label="Schließen minimiert in den Infobereich" hint="Das X beendet GameHub nicht. Beenden über das Symbol unten rechts.">
          <Toggle checked={settings.closeToTray} onChange={(v) => update({ closeToTray: v })} />
        </Row>
      </Section>

      <Section title="System" action={
        <button className="link" onClick={copySystemInfo} disabled={!sys}>
          {copied ? "Kopiert" : "Infos kopieren"}
        </button>
      }>
        <Row label="Windows">
          <span className="value">{sys ? `${sys.osName} · Build ${sys.osBuildFull}` : "…"}</span>
        </Row>
        <Row label="Grafikkarte">
          <span className="value">
            {sys ? (sys.gpus.length ? sys.gpus.map((g) => g.name).join(", ") : "nicht erkannt") : "…"}
          </span>
        </Row>
        <Row label="Video-Encoder für Clips">
          <span className="value">{sys ? encoderLabel[sys.recommendedEncoder] : "…"}</span>
        </Row>
        <Row label="Discord-Ton getrennt aufnehmen" hint="Benötigt Windows 10 Build 20348 oder Windows 11.">
          {sys && (
            <span className={"badge " + (sys.processLoopbackSupported ? "ok" : "warn")}>
              {sys.processLoopbackSupported ? "unterstützt" : "nicht unterstützt"}
            </span>
          )}
        </Row>
      </Section>

      <Section title="Info">
        <Row label="Version">
          <span className="value">{version}</span>
        </Row>
        <Row label="Einstellungsdatei" hint={path}>
          <button className="btn" onClick={() => revealItemInDir(path).catch((e) => setError(String(e)))}>
            Im Explorer zeigen
          </button>
        </Row>
      </Section>
    </div>
  );
}

function Section({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section className="section">
      <div className="section-head">
        <h2>{title}</h2>
        {action}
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
