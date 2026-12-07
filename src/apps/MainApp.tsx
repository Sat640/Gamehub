import { useEffect, useState } from "react";
import { Brush, Settings } from "lucide-react";
import { Toaster } from "../components/Toaster";
import { Titlebar } from "../components/Titlebar";
import { Dashboard } from "../components/Dashboard";
import { OpenPanel, type OpenId } from "../components/OpenPanel";
import { MiniPlayer } from "../widgets/music/MiniPlayer";
import { RecIndicator } from "../components/RecIndicator";
import { AppearanceProvider, Backdrop } from "../lib/appearance";

// Das normale GameHub-Fenster.
export function MainApp() {
  const [open, setOpen] = useState<OpenId>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(null);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <AppearanceProvider>
    <div className="app main-app">
      <Backdrop />
      <Titlebar
        actions={
          <>
          <RecIndicator onClick={() => setOpen("clips")} />
          <button className="tb-btn" title="Anpassen" onClick={() => setOpen("appearance")}>
            <Brush size={15} strokeWidth={1.75} />
          </button>
          <button className="tb-btn" title="Einstellungen" onClick={() => setOpen("settings")}>
            <Settings size={15} strokeWidth={1.75} />
          </button>
          </>
        }
      />
      <main className="content">
        <Dashboard onOpen={setOpen} />
      </main>
      <MiniPlayer onOpen={() => setOpen("music")} />
      <OpenPanel open={open} onClose={() => setOpen(null)} />
      <Toaster />
    </div>
    </AppearanceProvider>
  );
}
