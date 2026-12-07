// Alle Bereiche (Kacheln) an einer Stelle.
// Jeder Bereich hat eine kompakte Kachel für die Übersicht und eine Detail-Ansicht,
// die groß aufgeht oder als eigenes Fenster abgelöst werden kann.
import type { ComponentType } from "react";
import { AppWindow, Clapperboard, Gamepad2, MessagesSquare, Music2, Play, SkipBack, SkipForward } from "lucide-react";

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

/* ---------- Spiele ---------- */
function GamesTile() {
  return (
    <div className="tile-games">
      <div className="cover-row">
        {Array.from({ length: 6 }).map((_, i) => (
          <div key={i} className="cover-slot" />
        ))}
      </div>
      <p className="tile-note">Noch keine Spiele. Die automatische Erkennung kommt in Etappe 2.</p>
    </div>
  );
}

function GamesPanel() {
  return (
    <Planned
      stage={2}
      items={[
        "Installierte Spiele von Steam, Epic, EA, Ubisoft und Riot automatisch finden",
        "Kacheln mit Cover, Suche und Favoriten",
        "Spiele direkt starten, eigene .exe hinzufügen",
      ]}
    />
  );
}

/* ---------- Clips ---------- */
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
    <Planned
      stage={4}
      items={[
        "Die letzten 15–120 Sekunden dauerhaft im Hintergrund puffern",
        "Clip per Hotkey speichern, mit getrennten Tonspuren (Mikrofon, Discord, PC-Ton)",
        "Galerie und Editor zum Schneiden (Etappe 5)",
      ]}
    />
  );
}

/* ---------- Musik ---------- */
function MusicTile() {
  return (
    <div className="tile-music">
      <div className="album-slot" />
      <div className="music-meta">
        <div className="music-title">Nichts wird abgespielt</div>
        <div className="tile-note">Lokale Musik und Spotify ab Etappe 3</div>
        <div className="music-controls">
          <button className="icon-btn" disabled><SkipBack size={15} /></button>
          <button className="icon-btn" disabled><Play size={15} /></button>
          <button className="icon-btn" disabled><SkipForward size={15} /></button>
        </div>
      </div>
    </div>
  );
}

function MusicPanel() {
  return (
    <Planned
      stage={3}
      items={[
        "Musikordner abspielen (mp3, flac, ogg) mit Playlist und Lautstärke",
        "Spotify steuern: aktueller Song mit Cover, Play/Pause, Weiter",
        "Mini-Player, der überall sichtbar bleibt",
      ]}
    />
  );
}

/* ---------- Discord ---------- */
function DiscordTile() {
  return (
    <div className="tile-stack">
      <div className="status-line">
        <span className="dot" />
        <span>Status unbekannt</span>
      </div>
      <p className="tile-note">Anzeige und Start-Knopf kommen in Etappe 3.</p>
    </div>
  );
}

function DiscordPanel() {
  return <Planned stage={3} items={["Anzeigen, ob Discord läuft", "Discord mit einem Klick starten"]} />;
}

/* ---------- Programme ---------- */
function ProgramsTile() {
  return (
    <div className="tile-stack">
      <div className="app-row">
        {Array.from({ length: 5 }).map((_, i) => (
          <div key={i} className="app-slot" />
        ))}
      </div>
      <p className="tile-note">Schnellstart-Leiste kommt in Etappe 3.</p>
    </div>
  );
}

function ProgramsPanel() {
  return (
    <Planned
      stage={3}
      items={["Eigene Programme hinzufügen (Name, Pfad, Symbol aus der .exe)", "Mit einem Klick starten"]}
    />
  );
}

function Planned({ stage, items }: { stage: number; items: string[] }) {
  return (
    <div className="planned">
      <p className="muted">Dieser Bereich wird in Etappe {stage} gebaut. Geplant:</p>
      <ul>
        {items.map((t) => (
          <li key={t}>{t}</li>
        ))}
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
