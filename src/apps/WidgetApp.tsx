import { useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Pin, PinOff } from "lucide-react";
import { Toaster } from "../components/Toaster";
import { AppearanceProvider } from "../lib/appearance";
import { Titlebar } from "../components/Titlebar";
import { widgetById } from "../widgets/registry";

// Ein abgelöster Bereich als eigenes kleines Fenster (z. B. Musik neben dem Spiel).
export function WidgetApp({ id }: { id: string }) {
  const w = widgetById(id);
  const [pinned, setPinned] = useState(true);

  if (!w) return null;

  const togglePin = async () => {
    await getCurrentWindow().setAlwaysOnTop(!pinned);
    setPinned(!pinned);
  };

  return (
    <AppearanceProvider>
    <div className="app widget-window">
      <Titlebar
        title={w.title}
        maximizable={false}
        actions={
          <button
            className={"tb-btn" + (pinned ? " tb-active" : "")}
            title={pinned ? "Immer im Vordergrund: an" : "Immer im Vordergrund: aus"}
            onClick={togglePin}
          >
            {pinned ? <Pin size={14} /> : <PinOff size={14} />}
          </button>
        }
      />
      <main className="content widget-body">
        <w.Panel />
      </main>
      <Toaster />
    </div>
    </AppearanceProvider>
  );
}
