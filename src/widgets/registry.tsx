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

export type WidgetId = "games" | "music" | "discord" | "programs" | "clips";

export interface WidgetDef {
  id: WidgetId;
  title: string;
  icon: ComponentType<{ size?: number; strokeWidth?: number }>;
  /** Breite im 12-Spalten-Raster */
  span: number;
  Tile: ComponentType;
  Panel: ComponentType;
}

/* ---------- Clips (Etappe 4) ---------- */
function ClipsTile() {
  return (
    <div className="tile-stack">
      <div className="status-line">
        <span className="dot" />
        <span>Replay-Puffer aus</span>
      </div>
      <div className="kv">
        <span>Clip speichern</span>
        <kbd>Alt+F10</kbd>
      </div>
      <div className="kv">
        <span>Länge</span>
        <span>30 s</span>
      </div>
      <p className="tile-note">Aufnahme kommt in Etappe 4.</p>
    </div>
  );
}

function ClipsPanel() {
  return (
    <div className="planned">
      <p className="muted">Dieser Bereich wird in Etappe 4 gebaut. Geplant:</p>
      <ul>
        <li>Die letzten 15–120 Sekunden dauerhaft im Hintergrund puffern</li>
        <li>Clip per Hotkey speichern, mit getrennten Tonspuren (Mikrofon, Discord, PC-Ton)</li>
        <li>Galerie und Editor zum Schneiden (Etappe 5)</li>
      </ul>
    </div>
  );
}

export const widgets: WidgetDef[] = [
  { id: "games", title: "Spiele", icon: Gamepad2, span: 8, Tile: GamesTile, Panel: GamesPanel },
  { id: "clips", title: "Clips", icon: Clapperboard, span: 4, Tile: ClipsTile, Panel: ClipsPanel },
  { id: "music", title: "Musik", icon: Music2, span: 5, Tile: MusicTile, Panel: MusicPanel },
  { id: "discord", title: "Discord", icon: MessagesSquare, span: 3, Tile: DiscordTile, Panel: DiscordPanel },
  { id: "programs", title: "Programme", icon: AppWindow, span: 4, Tile: ProgramsTile, Panel: ProgramsPanel },
];

export const widgetById = (id: string) => widgets.find((w) => w.id === id);
