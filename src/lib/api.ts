// Verbindung zur Rust-Seite. Jede Funktion hier ruft ein #[tauri::command] auf.
import { invoke } from "@tauri-apps/api/core";

export interface Settings {
  autostart: boolean;
  startMinimized: boolean;
  closeToTray: boolean;
  videoEncoder: "" | "nvenc" | "amf" | "qsv" | "x264";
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
};

export const encoderLabel: Record<SystemInfo["recommendedEncoder"], string> = {
  nvenc: "NVENC (Nvidia)",
  amf: "AMF (AMD)",
  qsv: "Quick Sync (Intel)",
  x264: "x264 (Prozessor)",
};
