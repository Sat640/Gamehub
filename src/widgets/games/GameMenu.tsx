import { useState } from "react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { ContextMenu, type MenuItem } from "../../components/ContextMenu";
import { PromptDialog } from "../../components/PromptDialog";
import { chooseCoverDialog, gamesApi, launchGame, type Game } from "../../lib/games";
import { toast } from "../../lib/toast";

const run = (p: Promise<unknown>) => p.catch((e) => toast(String(e), "error"));

export interface MenuState {
  game: Game;
  x: number;
  y: number;
}

// Rechtsklick-Menü für ein Spiel, inklusive Umbenennen-Dialog.
export function GameMenu({ state, onClose }: { state: MenuState | null; onClose: () => void }) {
  const [renaming, setRenaming] = useState<Game | null>(null);

  const items = (g: Game): MenuItem[] => {
    const list: MenuItem[] = [
      { label: "Starten", onClick: () => launchGame(g) },
      {
        label: g.favorite ? "Aus Favoriten entfernen" : "Zu Favoriten",
        onClick: () => run(gamesApi.setFavorite(g.id, !g.favorite)),
      },
      { label: "Umbenennen …", onClick: () => setRenaming(g), separatorBefore: true },
      { label: "Cover ändern …", onClick: () => chooseCoverDialog(g) },
    ];
    if (g.customCover) list.push({ label: "Cover zurücksetzen", onClick: () => run(gamesApi.resetCover(g.id)) });
    const location = g.exe ?? g.installDir;
    if (location) list.push({ label: "Im Explorer zeigen", onClick: () => run(revealItemInDir(location)) });
    if (g.source === "manual") {
      list.push({
        label: "Aus der Liste entfernen",
        danger: true,
        separatorBefore: true,
        onClick: () => run(gamesApi.removeManual(g.id)),
      });
    } else {
      list.push({
        label: g.hidden ? "Wieder einblenden" : "Ausblenden",
        separatorBefore: true,
        onClick: () => run(gamesApi.setHidden(g.id, !g.hidden)),
      });
    }
    return list;
  };

  return (
    <>
      {state && <ContextMenu x={state.x} y={state.y} items={items(state.game)} onClose={onClose} />}
      {renaming && (
        <PromptDialog
          title="Spiel umbenennen"
          initial={renaming.name}
          hint="Leer lassen, um den ursprünglichen Namen wiederherzustellen."
          onSubmit={(name) => run(gamesApi.rename(renaming.id, name))}
          onClose={() => setRenaming(null)}
        />
      )}
    </>
  );
}
