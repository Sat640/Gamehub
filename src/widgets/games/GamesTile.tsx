import { useState } from "react";
import { Play, Plus } from "lucide-react";
import { addGameDialog, launchGame, sortForTile, useLibrary } from "../../lib/games";
import { GameCover } from "./GameCover";
import { GameMenu, type MenuState } from "./GameMenu";

const SLOTS = 6;

// Kompakte Kachel: Favoriten und zuletzt gespielte Spiele, Klick startet direkt.
export function GamesTile() {
  const games = useLibrary();
  const [menu, setMenu] = useState<MenuState | null>(null);

  if (!games) return <p className="tile-note">Suche Spiele …</p>;

  const visible = games.filter((g) => !g.hidden);
  if (!visible.length) {
    return (
      <div className="tile-games">
        <div className="cover-row">
          {Array.from({ length: SLOTS }).map((_, i) => (
            <div key={i} className="cover-slot" />
          ))}
        </div>
        <div className="tile-foot">
          <span className="tile-note">Keine Spiele gefunden.</span>
          <button
            className="btn btn-small"
            onClick={(e) => {
              e.stopPropagation();
              addGameDialog();
            }}
          >
            <Plus size={13} /> Spiel hinzufügen
          </button>
        </div>
      </div>
    );
  }

  const top = sortForTile(visible).slice(0, SLOTS);
  const favorites = visible.filter((g) => g.favorite).length;

  return (
    <div className="tile-games">
      <div className="cover-row">
        {top.map((g) => (
          <button
            key={g.id}
            className="tile-cover"
            title={`${g.name} starten`}
            onClick={(e) => {
              e.stopPropagation();
              launchGame(g);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              setMenu({ game: g, x: e.clientX, y: e.clientY });
            }}
          >
            <GameCover game={g} />
            {g.favorite && <span className="cover-fav" />}
            <span className="cover-hover">
              <span className="play-btn">
                <Play size={16} fill="currentColor" />
              </span>
              <span className="cover-name">{g.name}</span>
            </span>
          </button>
        ))}
        {Array.from({ length: SLOTS - top.length }).map((_, i) => (
          <div key={i} className="cover-slot" />
        ))}
      </div>
      <div className="tile-foot">
        <span className="tile-note">
          {visible.length} {visible.length === 1 ? "Spiel" : "Spiele"}
          {favorites > 0 && ` · ${favorites} ${favorites === 1 ? "Favorit" : "Favoriten"}`}
        </span>
        <span className="tile-note">Klick auf ein Cover startet das Spiel</span>
      </div>
      <GameMenu state={menu} onClose={() => setMenu(null)} />
    </div>
  );
}
