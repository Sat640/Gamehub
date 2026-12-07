import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Clapperboard, Library, MessagesSquare, Music2, Play } from "lucide-react";
import { launchGame, relativeTime, useLibrary, type Game } from "../lib/games";
import { useReplay } from "../lib/replay";
import { useDiscord } from "../lib/discord";
import { useNowPlaying } from "../lib/music";
import type { WidgetId } from "../widgets/registry";

function greeting(h: number) {
  if (h < 5) return "Gute Nacht";
  if (h < 11) return "Guten Morgen";
  if (h < 18) return "Hallo";
  if (h < 22) return "Guten Abend";
  return "Gute Nacht";
}

function useNow() {
  const [now, setNow] = useState(new Date());
  useEffect(() => {
    const t = setInterval(() => setNow(new Date()), 10_000);
    return () => clearInterval(t);
  }, []);
  return now;
}

/** Welches Spiel groß gezeigt wird: zuletzt gespielt, sonst Favorit, sonst eins mit Bild */
function pickGame(games: Game[]): { game: Game; kicker: string } | null {
  const visible = games.filter((g) => !g.hidden);
  const last = [...visible].filter((g) => g.lastPlayed).sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0))[0];
  if (last) return { game: last, kicker: `Zuletzt gespielt · ${relativeTime(last.lastPlayed)}` };
  const fav = visible.find((g) => g.favorite && (g.hero || g.cover));
  if (fav) return { game: fav, kicker: "Favorit" };
  const any = visible.find((g) => g.hero) ?? visible.find((g) => g.cover);
  return any ? { game: any, kicker: "Aus deiner Bibliothek" } : null;
}

export function Hero({ onOpen }: { onOpen: (id: WidgetId) => void }) {
  const games = useLibrary();
  const now = useNow();
  const rec = useReplay();
  const discord = useDiscord();
  const np = useNowPlaying();
  const pick = games ? pickGame(games) : null;
  const g = pick?.game;
  const bg = g?.hero ?? g?.cover ?? null;

  return (
    <section className={"hero" + (g?.hero ? " has-hero" : bg ? " has-cover" : "")}>
      {bg && <div className="hero-bg" style={{ backgroundImage: `url("${convertFileSrc(bg)}")` }} />}
      <div className="hero-shade" />
      <div className="hero-content">
        {g ? (
          <>
            <div className="hero-kicker">{pick!.kicker}</div>
            {g.logo ? <img className="hero-logo" src={convertFileSrc(g.logo)} alt={g.name} draggable={false} /> : <h1 className="hero-title">{g.name}</h1>}
            <div className="hero-actions">
              <button className="btn-hero primary" onClick={() => launchGame(g)}>
                <Play size={16} fill="currentColor" /> Spielen
              </button>
              <button className="btn-hero ghost" onClick={() => onOpen("games")}>
                <Library size={15} /> Bibliothek
              </button>
            </div>
          </>
        ) : (
          <>
            <div className="hero-kicker">Willkommen bei GameHub</div>
            <h1 className="hero-title">Deine Spiele an einem Ort</h1>
            <div className="hero-actions">
              <button className="btn-hero primary" onClick={() => onOpen("games")}>
                <Library size={15} /> Spiele ansehen
              </button>
            </div>
          </>
        )}
      </div>
      <div className="hero-side">
        <div className="hero-greet">{greeting(now.getHours())}</div>
        <div className="hero-clock">{now.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" })}</div>
        <div className="hero-date">{now.toLocaleDateString("de-DE", { weekday: "long", day: "numeric", month: "long" })}</div>
        <div className="hero-chips">
          <button className={"chip" + (rec?.running ? " rec" : "")} onClick={() => onOpen("clips")} title="Replay-Puffer">
            <Clapperboard size={13} />
            {rec?.running ? "Aufnahme läuft" : "Aufnahme aus"}
          </button>
          <button className={"chip" + (discord?.running ? " online" : "")} onClick={() => onOpen("discord")} title="Discord">
            <MessagesSquare size={13} />
            {discord?.running ? "Discord online" : "Discord aus"}
          </button>
          {np && (
            <button className="chip music" onClick={() => onOpen("music")} title={`${np.title} – ${np.artist}`}>
              <Music2 size={13} />
              <span className="chip-text">{np.title}</span>
            </button>
          )}
        </div>
      </div>
    </section>
  );
}
