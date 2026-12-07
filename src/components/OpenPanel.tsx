import { Brush, Settings as SettingsIcon } from "lucide-react";
import { api } from "../lib/api";
import { widgetById, type WidgetId } from "../widgets/registry";
import { Panel } from "./Panel";
import { SettingsView } from "./SettingsView";
import { AppearanceView } from "./AppearanceView";

export type OpenId = WidgetId | "settings" | "appearance" | null;

// Zeigt die große Ansicht für den gerade geöffneten Bereich (oder nichts).
export function OpenPanel({ open, onClose }: { open: OpenId; onClose: () => void }) {
  if (!open) return null;

  if (open === "settings") {
    return (
      <Panel title="Einstellungen" icon={SettingsIcon} onClose={onClose}>
        <SettingsView />
      </Panel>
    );
  }

  if (open === "appearance") {
    return (
      <Panel title="Anpassen" icon={Brush} onClose={onClose}>
        <AppearanceView />
      </Panel>
    );
  }

  const w = widgetById(open);
  if (!w) return null;
  return (
    <Panel title={w.title} icon={w.icon} onClose={onClose} onDetach={() => api.openWidgetWindow(w.id, w.title)}>
      <w.Panel />
    </Panel>
  );
}
