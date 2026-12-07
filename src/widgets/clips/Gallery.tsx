import { useMemo, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { Film, MoreHorizontal, Scissors, Search } from "lucide-react";
import { ContextMenu, type MenuItem } from "../../components/ContextMenu";
import { PromptDialog } from "../../components/PromptDialog";
import { clips, formatDate, formatDuration, useClips, type ClipEntry } from "../../lib/clips";
import { formatSize } from "../../lib/replay";
import { toast } from "../../lib/toast";

export function ClipThumb({ clip, compact }: { clip: ClipEntry; compact?: boolean }) {
  return (
    <div className={"clip-thumb" + (compact ? " compact" : "")}>
      {clip.thumb ? <img src={convertFileSrc(clip.thumb)} alt="" draggable={false} /> : <Film size={22} strokeWidth={1.5} />}
      {clip.duration != null && <span className="clip-dur">{formatDuration(clip.duration)}</span>}
      {clip.exported && <span className="clip-badge">Export</span>}
      <span className="clip-edit">
        <Scissors size={14} /> Bearbeiten
      </span>
    </div>
  );
}

export function Gallery() {
  const list = useClips();
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "clips" | "exports">("all");
  const [menu, setMenu] = useState<{ c: ClipEntry; x: number; y: number } | null>(null);
  const [renaming, setRenaming] = useState<ClipEntry | null>(null);
  const [deleting, setDeleting] = useState<ClipEntry | null>(null);

  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    return (list ?? [])
      .filter((c) => (filter === "all" ? true : filter === "exports" ? c.exported : !c.exported))
      .filter((c) => !q || `${c.game} ${c.name}`.toLowerCase().includes(q));
  }, [list, query, filter]);

  const items = (c: ClipEntry): MenuItem[] => [
    { label: "Bearbeiten", onClick: () => clips.openEditor(c.path) },
    { label: "Umbenennen …", onClick: () => setRenaming(c), separatorBefore: true },
    { label: "Im Explorer zeigen", onClick: () => revealItemInDir(c.path).catch((e) => toast(String(e), "error")) },
    { label: "Löschen …", danger: true, separatorBefore: true, onClick: () => setDeleting(c) },
  ];

  if (!list) return <p className="muted">Lade Clips …</p>;

  return (
    <div className="gallery">
      <div className="toolbar">
        <label className="search">
          <Search size={14} />
          <input className="input" placeholder="Clips durchsuchen" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <div className="segmented">
          <button className={filter === "all" ? "on" : ""} onClick={() => setFilter("all")}>
            Alle
          </button>
          <button className={filter === "clips" ? "on" : ""} onClick={() => setFilter("clips")}>
            Aufnahmen
          </button>
          <button className={filter === "exports" ? "on" : ""} onClick={() => setFilter("exports")}>
            Exporte
          </button>
        </div>
        <div className="spacer" />
        <span className="muted small">{list.length} Clips</span>
      </div>

      {list.length === 0 && (
        <div className="empty">
          Noch keine Clips. Schalte im Reiter „Aufnahme“ den Replay-Puffer ein und drücke im Spiel den Hotkey (Standard Alt+F10).
        </div>
      )}

      <div className="clip-grid">
        {shown.map((c) => (
          <div
            key={c.path}
            className="clip-card"
            onClick={() => clips.openEditor(c.path)}
            onContextMenu={(e) => {
              e.preventDefault();
              setMenu({ c, x: e.clientX, y: e.clientY });
            }}
          >
            <ClipThumb clip={c} />
            <div className="clip-meta">
              <div className="clip-text">
                <div className="clip-title" title={c.name}>
                  {c.game}
                </div>
                <div className="clip-sub">
                  {formatDate(c.modified)} · {formatSize(c.size)}
                </div>
              </div>
              <button
                className="icon-btn more-btn"
                title="Mehr"
                onClick={(e) => {
                  e.stopPropagation();
                  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                  setMenu({ c, x: r.left - 140, y: r.bottom + 2 });
                }}
              >
                <MoreHorizontal size={15} />
              </button>
            </div>
          </div>
        ))}
      </div>

      {menu && <ContextMenu x={menu.x} y={menu.y} items={items(menu.c)} onClose={() => setMenu(null)} />}
      {renaming && (
        <PromptDialog
          title="Clip umbenennen"
          initial={renaming.name.replace(/\.(mkv|mp4)$/i, "")}
          onSubmit={(v) => clips.rename(renaming.path, v)}
          onClose={() => setRenaming(null)}
        />
      )}
      {deleting && (
        <PromptDialog
          title="Clip löschen?"
          initial={deleting.name}
          hint="Der Clip wird in den Papierkorb verschoben und kann dort wiederhergestellt werden."
          confirmLabel="Löschen"
          readOnly
          danger
          onSubmit={() => clips.remove(deleting.path)}
          onClose={() => setDeleting(null)}
        />
      )}
    </div>
  );
}
