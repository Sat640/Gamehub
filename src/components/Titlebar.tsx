import { useEffect, useState, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";

// Eigene Titelleiste (das Windows-Standard-Fenster ist ausgeblendet).
// Bereiche mit data-tauri-drag-region kann man zum Verschieben anfassen.
export function Titlebar({
  title = "GameHub",
  actions,
  maximizable = true,
  minimizable = true,
}: {
  title?: string;
  actions?: ReactNode;
  maximizable?: boolean;
  minimizable?: boolean;
}) {
  const win = getCurrentWindow();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!maximizable) return;
    win.isMaximized().then(setMaximized);
    const unlisten = win.onResized(() => win.isMaximized().then(setMaximized));
    return () => {
      unlisten.then((f) => f());
    };
  }, []);

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar-brand" data-tauri-drag-region>
        <LogoMark />
        <span data-tauri-drag-region>{title}</span>
      </div>
      <div className="titlebar-controls">
        {actions}
        {actions && <div className="tb-sep" />}
        {minimizable && (
          <button className="tb-btn" title="Minimieren" onClick={() => win.minimize()}>
            <svg width="10" height="10" viewBox="0 0 10 10"><path d="M0 5h10" stroke="currentColor" /></svg>
          </button>
        )}
        {maximizable && (
          <button className="tb-btn" title={maximized ? "Verkleinern" : "Maximieren"} onClick={() => win.toggleMaximize()}>
            {maximized ? (
              <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor">
                <path d="M2.5 2.5V.5h7v7h-2" /><rect x=".5" y="2.5" width="7" height="7" />
              </svg>
            ) : (
              <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor">
                <rect x=".5" y=".5" width="9" height="9" />
              </svg>
            )}
          </button>
        )}
        <button className="tb-btn tb-close" title="Schließen" onClick={() => win.close()}>
          <svg width="10" height="10" viewBox="0 0 10 10" stroke="currentColor"><path d="M0 0l10 10M10 0L0 10" /></svg>
        </button>
      </div>
    </header>
  );
}

export function LogoMark({ size = 14 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 1024 1024" aria-hidden>
      <rect x="0" y="0" width="1024" height="1024" rx="220" fill="var(--accent)" />
      <path d="M 688 364 A 230 230 0 1 0 742 512 L 540 512" fill="none" stroke="#111214" strokeWidth="120" />
    </svg>
  );
}

export function Clock() {
  const fmt = () => new Date().toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" });
  const [time, setTime] = useState(fmt);
  useEffect(() => {
    const t = setInterval(() => setTime(fmt()), 5000);
    return () => clearInterval(t);
  }, []);
  return <span className="clock">{time}</span>;
}
