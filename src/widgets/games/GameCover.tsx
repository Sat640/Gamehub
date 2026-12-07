import { useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Game } from "../../lib/games";

// Cover-Bild, oder ein Platzhalter mit Symbol und Name.
export function GameCover({ game }: { game: Game }) {
  const [failed, setFailed] = useState<string | null>(null);

  if (game.cover && failed !== game.cover) {
    return (
      <img
        className="cover-img"
        src={convertFileSrc(game.cover)}
        alt=""
        draggable={false}
        onError={() => setFailed(game.cover)}
      />
    );
  }
  return (
    <div className="cover-ph">
      {game.icon && <img src={convertFileSrc(game.icon)} alt="" draggable={false} />}
      <span>{game.name}</span>
    </div>
  );
}
