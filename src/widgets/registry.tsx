// Alle Bereiche (Kacheln) an einer Stelle.
// Jeder Bereich hat eine kompakte Kachel für die Übersicht und eine Detail-Ansicht,
// die groß aufgeht oder als eigenes Fenster abgelöst werden kann.
import type { ComponentType } from "react";
import { AppWindow, Clapperboard, Gamepad2, MessagesSquare, Music2 } from "lucide-react";
import { GamesTile } from "./games/GamesTile";
import { GamesPanel } from "./games/GamesPanel";
import { MusicTile } from "./music/MusicTile";
import { MusicPanel } from "./music/MusicPanel";
import { DiscordPanel, DiscordTile } from "./discord/Discord";
import { ProgramsPanel, ProgramsTile } from "./programs/Programs";
import { ClipsPanel, ClipsTile } from "./clips/Clips";

export type WidgetId = "games" | "music" | "discord" | "programs" | "clips";

export interface WidgetDef {
  id: WidgetId;
  title: string;
  icon: ComponentType<{ size?: number; strokeWidth?: number }>;
  /** Breite im 12-Spalten-Raster (Standard) */
  span: number;
  /** Farbe des Symbols in der Kachel */
  hue: string;
  Tile: ComponentType;
  Panel: ComponentType;
}

export const widgets: WidgetDef[] = [
  { id: "games", title: "Spiele", icon: Gamepad2, span: 8, hue: "#f2913d", Tile: GamesTile, Panel: GamesPanel },
  { id: "clips", title: "Clips", icon: Clapperboard, span: 4, hue: "#e5484d", Tile: ClipsTile, Panel: ClipsPanel },
  { id: "music", title: "Musik", icon: Music2, span: 6, hue: "#3fbf7f", Tile: MusicTile, Panel: MusicPanel },
  { id: "discord", title: "Discord", icon: MessagesSquare, span: 3, hue: "#5865f2", Tile: DiscordTile, Panel: DiscordPanel },
  { id: "programs", title: "Programme", icon: AppWindow, span: 3, hue: "#2bb5c9", Tile: ProgramsTile, Panel: ProgramsPanel },
];

export const widgetById = (id: string) => widgets.find((w) => w.id === id);
