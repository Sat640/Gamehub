import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, type Settings } from "./api";
import { toast } from "./toast";

/** Einstellungen laden, aktuell halten (auch wenn ein anderes Fenster sie ändert)
 *  und Änderungen speichern. Schnell hintereinander folgende Änderungen (z. B. beim
 *  Ziehen eines Reglers) werden gesammelt und nur einmal gespeichert. */
export function useSettings() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const pending = useRef<Settings | null>(null);
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => toast(String(e), "error"));
    const un = listen<Settings>("settings-changed", (e) => {
      if (!pending.current) setSettings(e.payload);
    });
    return () => {
      un.then((f) => f());
      window.clearTimeout(timer.current);
    };
  }, []);

  const update = async (patch: Partial<Settings>) => {
    const base = pending.current ?? settings;
    if (!base) return;
    const next = { ...base, ...patch };
    pending.current = next;
    setSettings(next);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(async () => {
      const toSave = pending.current;
      if (!toSave) return;
      try {
        const saved = await api.saveSettings(toSave);
        if (pending.current === toSave) {
          pending.current = null;
          setSettings(saved);
        }
      } catch (e) {
        pending.current = null;
        toast(String(e), "error");
        api.getSettings().then(setSettings);
      }
    }, 180);
  };

  return { settings, update };
}
