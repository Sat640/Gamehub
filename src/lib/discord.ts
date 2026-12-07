import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toast } from "./toast";

export interface DiscordStatus {
  running: boolean;
  variant: string | null;
  mainPid: number | null;
  installed: boolean;
}

export function useDiscord() {
  const [status, setStatus] = useState<DiscordStatus | null>(null);
  useEffect(() => {
    invoke<DiscordStatus>("get_discord_status").then(setStatus);
    const un = listen<DiscordStatus>("discord-status", (e) => setStatus(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);
  return status;
}

export async function startDiscord(running: boolean) {
  try {
    await invoke("start_discord");
    toast(running ? "Discord wird geöffnet …" : "Discord wird gestartet …");
  } catch (e) {
    toast(String(e), "error");
  }
}
