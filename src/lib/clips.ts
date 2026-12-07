import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toast } from "./toast";

export interface ClipEntry {
  path: string;
  name: string;
  game: string;
  modified: number;
  size: number;
  duration: number | null;
  thumb: string | null;
  exported: boolean;
}

export const clips = {
  list: () => invoke<ClipEntry[]>("clips_list"),
  rename: (path: string, name: string) => invoke<string>("clips_rename", { path, name }).catch((e) => toast(String(e), "error")),
  remove: (path: string) => invoke("clips_delete", { path }).catch((e) => toast(String(e), "error")),
  openEditor: (path: string) => invoke("open_editor", { path }).catch((e) => toast(String(e), "error")),
};

export function useClips() {
  const [list, setList] = useState<ClipEntry[] | null>(null);
  useEffect(() => {
    let alive = true;
    const load = () => clips.list().then((l) => alive && setList(l));
    load();
    const a = listen("clips-updated", load);
    const b = listen("clip-saved", load);
    return () => {
      alive = false;
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);
  return list;
}

export function formatDate(unix: number) {
  const d = new Date(unix * 1000);
  const today = new Date();
  const yesterday = new Date();
  yesterday.setDate(today.getDate() - 1);
  const time = d.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" });
  if (d.toDateString() === today.toDateString()) return `Heute, ${time}`;
  if (d.toDateString() === yesterday.toDateString()) return `Gestern, ${time}`;
  return `${d.toLocaleDateString("de-DE", { day: "2-digit", month: "2-digit", year: "numeric" })}, ${time}`;
}

export function formatDuration(sec: number | null) {
  if (sec == null) return "";
  const m = Math.floor(sec / 60);
  const s = Math.round(sec % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}
