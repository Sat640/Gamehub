// Verbindung zur Rust-Seite. Jede Funktion hier ruft ein #[tauri::command] auf.
import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  autostart: boolean;
  startMinimized: boolean;
  closeToTray: boolean;
  videoEncoder: "" | "auto" | "nvenc" | "amf" | "qsv" | "x264";
  overlayHotkey: string;
  musicFolder: string;
  musicVolume: number;
  spotifyClientId: string;
  replayEnabled: boolean;
  replaySeconds: number;
  clipHotkey: string;
  clipFolder: string;
  captureMonitor: string;
  captureFps: number;
  captureResolution: string;
  captureQuality: "high" | "medium" | "low";
  micEnabled: boolean;
  micDevice: string;
  recordDiscord: boolean;
  recordSystem: boolean;
  outputDevice: string;
  avOffsetMs: number;
  clipSound: boolean;
  clipNotification: boolean;
  appearance: Appearance;
}

export interface TileConfig {
  id: string;
  visible: boolean;
  span: number;
}

export interface Appearance {
  background: string;
  dim: number;
  blur: number;
  accent: string;
  tileOpacity: number;
  showHero: boolean;
  tiles: TileConfig[];
}

export interface Gpu {
  name: string;
  vendor: string;
  vendorId: number;
  vramMb: number;
}

export interface SystemInfo {
  osName: string;
  osBuild: number;
  osBuildFull: string;
  gpus: Gpu[];
  recommendedEncoder: "nvenc" | "amf" | "qsv" | "x264";
  processLoopbackSupported: boolean;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  getSystemInfo: () => invoke<SystemInfo>("get_system_info"),
  getSettingsPath: () => invoke<string>("get_settings_path"),
  suspendHotkeys: (suspended: boolean) => invoke<void>("suspend_hotkeys", { suspended }),
  hideOverlay: (restore = true) => invoke<void>("hide_overlay", { restore }),
  openMainWindow: () => invoke<void>("open_main_window"),
  openWidgetWindow: (id: string, title: string) => invoke<void>("open_widget_window", { id, title }),
  setWallpaper: (path: string) => invoke<string>("set_wallpaper", { path }),
};

export const encoderLabel: Record<SystemInfo["recommendedEncoder"], string> = {
  nvenc: "NVENC (Nvidia)",
  amf: "AMF (AMD)",
  qsv: "Quick Sync (Intel)",
  x264: "x264 (Prozessor)",
};
