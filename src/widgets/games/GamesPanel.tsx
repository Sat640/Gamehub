import { useMemo, useState } from "react";
import { MoreHorizontal, Play, Plus, RefreshCw, Search, Star } from "lucide-react";
import { addGameDialog, gamesApi, launchGame, sourceLabel, useLibrary, type Game } from "../../lib/games";
import { toast } from "../../lib/toast";
import { GameCover } from "./GameCover";
import { GameMenu, type MenuState } from "./GameMenu";

type Filter = "all" | "favorites" | "hidden";
type Sort = "name" | "recent";

// Große Ansicht: alle Spiele mit Suche, Favoriten und Sortierung.
export function GamesPanel() {
  const games = useLibrary();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("name");
  const [menu, setMenu] = useState<MenuState | null>(null);
  const [refreshing, setRefreshing] = useState(false);

  const list = useMemo(() => {
    if (!games) return [];
    const q = query.trim().toLowerCase();
    return games
      .filter((g) => (filter === "hidden" ? g.hidden : !g.hidden))
      .filter((g) => filter !== "favorites" || g.favorite)
      .filter((g) => !q || g.name.toLowerCase().includes(q))
      .sort((a, b) =>
        sort === "recent"
          ? (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0) || a.name.localeCompare(b.name, "de")
          : a.name.localeCompare(b.name, "de"),
      );
  }, [games, query, filter, sort]);

  const hiddenCount = games?.filter((g) => g.hidden).length ?? 0;

  const refresh = async () => {
    setRefreshing(true);
    try {
      const g = await gamesApi.refresh();
      toast(`${g.filter((x) => !x.hidden).length} Spiele gefunden`);
    } catch (e) {
      toast(String(e), "error");
    } finally {
      setRefreshing(false);
    }
  };

  const openMenu = (g: Game, x: number, y: number) => setMenu({ game: g, x, y });

  return (
    <div className="games-panel">
      <div className="toolbar">
        <label className="search">
          <Search size={14} />
          <input
            className="input"
            placeholder="Spiele durchsuchen"
            value={query}
            autoFocus
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
        <div className="segmented">
          <button className={filter === "all" ? "on" : ""} onClick={() => setFilter("all")}>
            Alle
          </button>
          <button className={filter === "favorites" ? "on" : ""} onClick={() => setFilter("favorites")}>
            Favoriten
          </button>
          {(hiddenCount > 0 || filter === "hidden") && (
            <button className={filter === "hidden" ? "on" : ""} onClick={() => setFilter("hidden")}>
              Ausgeblendet ({hiddenCount})
            </button>
          )}
        </div>
        <select className="select" value={sort} onChange={(e) => setSort(e.target.value as Sort)}>
          <option value="name">Name</option>
          <option value="recent">Zuletzt gespielt</option>
        </select>
        <div className="spacer" />
        <button className="icon-btn" title="Neu suchen" onClick={refresh} disabled={refreshing}>
          <RefreshCw size={15} className={refreshing ? "spin" : ""} />
        </button>
        <button className="btn" onClick={addGameDialog}>
          <Plus size={14} /> Spiel hinzufügen
        </button>
      </div>

      {!games && <p className="muted">Suche Spiele …</p>}
      {games && list.length === 0 && (
        <div className="empty">
          {query
            ? `Kein Spiel passt zu „${query}“.`
            : filter === "favorites"
              ? "Noch keine Favoriten. Klick auf den Stern bei einem Spiel."
              : filter === "hidden"
                ? "Keine ausgeblendeten Spiele."
                : "Keine Spiele gefunden. Füge eins über „Spiel hinzufügen“ hinzu."}
        </div>
      )}

      <div className="game-grid">
        {list.map((g) => (
          <div
            key={g.id}
            className="game-card"
            onClick={() => launchGame(g)}
            onContextMenu={(e) => {
              e.preventDefault();
              openMenu(g, e.clientX, e.clientY);
            }}
          >
            <div className="game-cover">
              <GameCover game={g} />
              <span className="cover-hover">
                <span className="play-btn">
                  <Play size={18} fill="currentColor" />
                </span>
              </span>
              <button
                className={"fav-btn" + (g.favorite ? " on" : "")}
                title={g.favorite ? "Aus Favoriten entfernen" : "Zu Favoriten"}
                onClick={(e) => {
                  e.stopPropagation();
                  gamesApi.setFavorite(g.id, !g.favorite).catch((err) => toast(String(err), "error"));
                }}
              >
                <Star size={14} fill={g.favorite ? "currentColor" : "none"} />
              </button>
            </div>
            <div className="game-meta">
              <div className="game-text">
                <div className="game-name" title={g.name}>
                  {g.name}
                </div>
                <div className="game-source">{sourceLabel[g.source]}</div>
              </div>
              <button
                className="icon-btn more-btn"
                title="Mehr"
                onClick={(e) => {
                  e.stopPropagation();
                  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                  openMenu(g, r.left, r.bottom + 2);
                }}
              >
                <MoreHorizontal size={15} />
              </button>
            </div>
          </div>
        ))}
      </div>

      <GameMenu state={menu} onClose={() => setMenu(null)} />
    </div>
  );
}
