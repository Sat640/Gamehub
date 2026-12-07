import { useEffect, useState } from "react";
import { api, type Settings } from "./api";
import { toast } from "./toast";

/** Einstellungen laden und Änderungen sofort speichern */
export function useSettings() {
  const [settings, setSettings] = useState<Settings | null>(null);

  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => toast(String(e), "error"));
  }, []);

  const update = async (patch: Partial<Settings>) => {
    if (!settings) return;
    const prev = settings;
    const next = { ...settings, ...patch };
    setSettings(next);
    try {
      setSettings(await api.saveSettings(next));
    } catch (e) {
      setSettings(prev);
      toast(String(e), "error");
    }
  };

  return { settings, update };
}
