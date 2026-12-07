import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AppWindow, Brush, Settings, X } from "lucide-react";
import { api } from "../lib/api";
import { Toaster } from "../components/Toaster";
import { Clock, LogoMark } from "../components/Titlebar";
import { Dashboard } from "../components/Dashboard";
import { OpenPanel, type OpenId } from "../components/OpenPanel";
import { MiniPlayer } from "../widgets/music/MiniPlayer";
import { RecIndicator } from "../components/RecIndicator";
import { AppearanceProvider } from "../lib/appearance";

// Overlay über dem Spiel. Das Fenster selbst ist durchsichtig,
// der dunkle Hintergrund kommt von .overlay-root.
export function OverlayApp() {
  const [open, setOpen] = useState<OpenId>(null);
  const [hotkey, setHotkey] = useState("Alt+G");
  const [shownAt, setShownAt] = useState(0);
  const openRef = useRef(open);
  openRef.current = open;

  useEffect(() => {
    document.documentElement.classList.add("overlay-mode");
    const loadHotkey = () => api.getSettings().then((s) => setHotkey(s.overlayHotkey));
    loadHotkey();
    // Bei jedem Öffnen: Übersicht zeigen, Einblende-Animation neu starten
    const un = listen("overlay-shown", () => {
      setOpen(null);
      setShownAt(Date.now());
      loadHotkey();
    });
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (openRef.current) setOpen(null);
      else api.hideOverlay();
    };
    window.addEventListener("keydown", onKey);
    return () => {
      un.then((f) => f());
      window.removeEventListener("keydown", onKey);
    };
  }, []);

  return (
    <AppearanceProvider overlay>
    <div
      key={shownAt}
      className="overlay-root"
      onMouseDown={(e) => {
        // Klick ins Leere schließt das Overlay
        if (e.target === e.currentTarget) api.hideOverlay();
      }}
    >
      <header className="overlay-bar">
        <div className="titlebar-brand">
          <LogoMark />
          <span>GameHub</span>
        </div>
        <Clock />
        <div className="overlay-actions">
          <RecIndicator onClick={() => setOpen("clips")} />
          <span className="overlay-hint">
            {hotkey && <><kbd>{hotkey}</kbd> oder </>}<kbd>Esc</kbd> schließt
          </span>
          <button className="icon-btn" title="Im Fenster öffnen" onClick={() => api.openMainWindow()}>
            <AppWindow size={15} />
          </button>
          <button className="icon-btn" title="Anpassen" onClick={() => setOpen("appearance")}>
            <Brush size={15} />
          </button>
          <button className="icon-btn" title="Einstellungen" onClick={() => setOpen("settings")}>
            <Settings size={15} />
          </button>
          <button className="icon-btn" title="Schließen" onClick={() => api.hideOverlay()}>
            <X size={16} />
          </button>
        </div>
      </header>
      <div
        className="overlay-content"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) api.hideOverlay();
        }}
      >
        <Dashboard onOpen={setOpen} hero={false} />
      </div>
      <MiniPlayer onOpen={() => setOpen("music")} />
      <OpenPanel open={open} onClose={() => setOpen(null)} />
      <Toaster />
    </div>
    </AppearanceProvider>
  );
}
