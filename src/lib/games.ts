import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { toast } from "./toast";

export type GameSource = "steam" | "epic" | "ea" | "ubisoft" | "riot" | "manual";

export interface Game {
  id: string;
  name: string;
  source: GameSource;
  installDir: string | null;
  exe: string | null;
  cover: string | null;
  icon: string | null;
  hero: string | null;
  logo: string | null;
  favorite: boolean;
  hidden: boolean;
  lastPlayed: number | null;
  renamed: boolean;
  customCover: boolean;
}

export const sourceLabel: Record<GameSource, string> = {
  steam: "Steam",
  epic: "Epic Games",
  ea: "EA App",
  ubisoft: "Ubisoft Connect",
  riot: "Riot",
  manual: "Manuell",
};

export const gamesApi = {
  list: () => invoke<Game[]>("get_library"),
  refresh: () => invoke<Game[]>("refresh_library"),
  launch: (id: string) => invoke<void>("launch_game", { id }),
  setFavorite: (id: string, favorite: boolean) => invoke<Game[]>("set_favorite", { id, favorite }),
  setHidden: (id: string, hidden: boolean) => invoke<Game[]>("set_hidden", { id, hidden }),
  rename: (id: string, name: string) => invoke<Game[]>("rename_game", { id, name }),
  addManual: (path: string) => invoke<Game[]>("add_manual_game", { path }),
  removeManual: (id: string) => invoke<Game[]>("remove_manual_game", { id }),
  setCustomCover: (id: string, path: string) => invoke<Game[]>("set_custom_cover", { id, path }),
  resetCover: (id: string) => invoke<Game[]>("reset_cover", { id }),
};

/** Lädt die Bibliothek und hält sie aktuell (auch wenn ein anderes Fenster etwas ändert). */
export function useLibrary() {
  const [games, setGames] = useState<Game[] | null>(null);

  useEffect(() => {
    let alive = true;
    const load = () =>
      gamesApi
        .list()
        .then((g) => alive && setGames(g))
        .catch((e) => toast(String(e), "error"));
    load();
    const un = listen("library-updated", load);
    return () => {
      alive = false;
      un.then((f) => f());
    };
  }, []);

  return games;
}

/** Favoriten zuerst, dann zuletzt gespielt, dann alphabetisch */
export function sortForTile(games: Game[]) {
  return [...games].sort(
    (a, b) =>
      Number(b.favorite) - Number(a.favorite) ||
      (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0) ||
      a.name.localeCompare(b.name, "de"),
  );
}

export async function launchGame(game: Game) {
  try {
    toast(`${game.name} wird gestartet …`);
    await gamesApi.launch(game.id);
    // Aus dem Overlay heraus: Overlay schließen, das neue Spiel bekommt den Fokus
    if (getCurrentWindow().label === "overlay") await api.hideOverlay(false);
  } catch (e) {
    toast(String(e), "error");
  }
}

/** Datei-Dialog: .exe auswählen und als Spiel hinzufügen */
export async function addGameDialog() {
  const path = await open({
    title: "Spiel hinzufügen",
    multiple: false,
    directory: false,
    filters: [{ name: "Programme", extensions: ["exe"] }],
  });
  if (!path) return;
  try {
    await gamesApi.addManual(path);
    toast("Spiel hinzugefügt");
  } catch (e) {
    toast(String(e), "error");
  }
}

export async function chooseCoverDialog(game: Game) {
  const path = await open({
    title: `Cover für ${game.name}`,
    multiple: false,
    directory: false,
    filters: [{ name: "Bilder", extensions: ["jpg", "jpeg", "png", "webp"] }],
  });
  if (!path) return;
  try {
    await gamesApi.setCustomCover(game.id, path);
  } catch (e) {
    toast(String(e), "error");
  }
}

export function relativeTime(unix: number | null) {
  if (!unix) return "";
  const diff = Date.now() / 1000 - unix;
  if (diff < 90) return "gerade eben";
  if (diff < 3600) return `vor ${Math.round(diff / 60)} Min.`;
  if (diff < 86400) return `vor ${Math.round(diff / 3600)} Std.`;
  if (diff < 172800) return "gestern";
  return `vor ${Math.round(diff / 86400)} Tagen`;
}
