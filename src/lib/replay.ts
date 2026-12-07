import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toast } from "./toast";

export interface TrackStatus {
  name: string;
  state: string;
  ok: boolean;
  level: number;
}

export interface SavedClip {
  path: string;
  name: string;
  game: string;
  seconds: number;
  size: number;
}

export interface RecStatus {
  running: boolean;
  starting: boolean;
  saving: boolean;
  error: string | null;
  warning: string | null;
  encoder: string;
  encoderLabel: string;
  monitor: string;
  resolution: string;
  fpsTarget: number;
  fps: number;
  dropped: number;
  cpuFfmpeg: number;
  cpuApp: number;
  buffered: number;
  seconds: number;
  tracks: TrackStatus[];
  processLoopback: boolean;
  lastClip: SavedClip | null;
  gpuConvert: boolean;
}

export interface Monitor {
  id: string;
  name: string;
  width: number;
  height: number;
  primary: boolean;
  gpu: string;
  vendorId: number;
}

export interface AudioDevice {
  id: string;
  name: string;
}

export const replay = {
  status: () => invoke<RecStatus>("replay_status"),
  setEnabled: async (enabled: boolean) => {
    try {
      await invoke("replay_set_enabled", { enabled });
    } catch (e) {
      toast(String(e), "error");
    }
  },
  save: () => invoke("replay_save"),
  monitors: () => invoke<Monitor[]>("replay_monitors"),
  micDevices: () => invoke<AudioDevice[]>("replay_mic_devices"),
  outputDevices: () => invoke<AudioDevice[]>("replay_output_devices"),
  openFolder: () => invoke("open_clip_folder").catch((e) => toast(String(e), "error")),
  folderPath: () => invoke<string>("clip_folder_path"),
};

export function useReplay() {
  const [status, setStatus] = useState<RecStatus | null>(null);
  useEffect(() => {
    replay.status().then(setStatus);
    const un = listen<RecStatus>("replay-status", (e) => setStatus(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);
  return status;
}

/** Zuletzt gespeicherte Clips dieser Sitzung (für die Liste im Clips-Bereich) */
export function useRecentClips() {
  const [clips, setClips] = useState<SavedClip[]>([]);
  useEffect(() => {
    const un = listen<SavedClip>("clip-saved", (e) => setClips((c) => [e.payload, ...c].slice(0, 10)));
    return () => {
      un.then((f) => f());
    };
  }, []);
  return clips;
}

export function formatSize(bytes: number) {
  if (bytes > 1e9) return `${(bytes / 1e9).toFixed(1)} GB`;
  return `${Math.max(1, Math.round(bytes / 1e6))} MB`;
}
