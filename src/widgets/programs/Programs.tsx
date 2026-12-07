import { useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { AppWindow, MoreHorizontal, Plus } from "lucide-react";
import { ContextMenu, type MenuItem } from "../../components/ContextMenu";
import { PromptDialog } from "../../components/PromptDialog";
import { addProgramDialog, programs, usePrograms, type Program } from "../../lib/programs";
import { toast } from "../../lib/toast";

function ProgramIcon({ p, size }: { p: Program; size: number }) {
  return p.icon ? (
    <img src={convertFileSrc(p.icon)} width={size} height={size} alt="" draggable={false} />
  ) : (
    <AppWindow size={size * 0.7} strokeWidth={1.5} />
  );
}

type Edit = { kind: "name" | "args"; p: Program } | null;

/** Rechtsklick-Menü + Dialoge für ein Programm */
function useProgramMenu(list: Program[]) {
  const [menu, setMenu] = useState<{ p: Program; x: number; y: number } | null>(null);
  const [edit, setEdit] = useState<Edit>(null);

  const items = (p: Program): MenuItem[] => {
    const i = list.findIndex((x) => x.id === p.id);
    const out: MenuItem[] = [
      { label: "Starten", onClick: () => programs.launch(p) },
      { label: "Umbenennen …", onClick: () => setEdit({ kind: "name", p }), separatorBefore: true },
      { label: "Startparameter …", onClick: () => setEdit({ kind: "args", p }) },
    ];
    if (i > 0) out.push({ label: "Nach vorne", onClick: () => programs.move(p.id, -1) });
    if (i < list.length - 1) out.push({ label: "Nach hinten", onClick: () => programs.move(p.id, 1) });
    out.push({ label: "Im Explorer zeigen", onClick: () => revealItemInDir(p.path).catch((e) => toast(String(e), "error")) });
    out.push({ label: "Entfernen", danger: true, separatorBefore: true, onClick: () => programs.remove(p.id) });
    return out;
  };

  const ui = (
    <>
      {menu && <ContextMenu x={menu.x} y={menu.y} items={items(menu.p)} onClose={() => setMenu(null)} />}
      {edit && (
        <PromptDialog
          title={edit.kind === "name" ? "Programm umbenennen" : "Startparameter"}
          initial={edit.kind === "name" ? edit.p.name : edit.p.args}
          hint={edit.kind === "args" ? "Wird beim Start an das Programm übergeben, z. B. --minimized" : undefined}
          onSubmit={(v) =>
            edit.kind === "name" ? programs.update(edit.p.id, v, edit.p.args) : programs.update(edit.p.id, edit.p.name, v)
          }
          onClose={() => setEdit(null)}
        />
      )}
    </>
  );
  return { open: (p: Program, x: number, y: number) => setMenu({ p, x, y }), ui };
}

export function ProgramsTile() {
  const list = usePrograms();
  const menu = useProgramMenu(list ?? []);
  if (!list) return null;

  return (
    <div className="tile-stack">
      <div className="app-row">
        {list.slice(0, 8).map((p) => (
          <button
            key={p.id}
            className={"app-tile" + (p.missing ? " missing" : "")}
            title={p.missing ? `${p.name} (Datei fehlt)` : p.name}
            onClick={(e) => {
              e.stopPropagation();
              programs.launch(p);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              menu.open(p, e.clientX, e.clientY);
            }}
          >
            <span className="app-btn">
              <ProgramIcon p={p} size={28} />
            </span>
            <span className="app-label">{p.name}</span>
          </button>
        ))}
        <button
          className="app-slot app-add"
          title="Programm hinzufügen"
          onClick={(e) => {
            e.stopPropagation();
            addProgramDialog();
          }}
        >
          <Plus size={16} />
        </button>
      </div>
      {!list.length && <p className="tile-note">Füge Programme hinzu, die du oft startest.</p>}
      {menu.ui}
    </div>
  );
}

export function ProgramsPanel() {
  const list = usePrograms();
  const menu = useProgramMenu(list ?? []);
  if (!list) return null;

  return (
    <div className="programs-panel">
      <div className="toolbar">
        <span className="muted">{list.length} {list.length === 1 ? "Programm" : "Programme"}</span>
        <div className="spacer" />
        <button className="btn" onClick={addProgramDialog}>
          <Plus size={14} /> Programm hinzufügen
        </button>
      </div>
      {list.length === 0 && <div className="empty">Noch keine Programme. Füge z. B. OBS, deinen Browser oder Tools hinzu.</div>}
      <div className="prog-list">
        {list.map((p) => (
          <div
            key={p.id}
            className={"prog-row" + (p.missing ? " missing" : "")}
            onContextMenu={(e) => {
              e.preventDefault();
              menu.open(p, e.clientX, e.clientY);
            }}
          >
            <span className="prog-icon">
              <ProgramIcon p={p} size={28} />
            </span>
            <div className="prog-text">
              <div className="prog-name">{p.name}</div>
              <div className="prog-path" title={p.path}>
                {p.missing ? "Datei nicht gefunden: " : ""}
                {p.path}
                {p.args && <span className="prog-args"> {p.args}</span>}
              </div>
            </div>
            <button className="btn btn-small" onClick={() => programs.launch(p)} disabled={p.missing}>
              Starten
            </button>
            <button
              className="icon-btn"
              title="Mehr"
              onClick={(e) => {
                const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
                menu.open(p, r.left - 120, r.bottom + 2);
              }}
            >
              <MoreHorizontal size={15} />
            </button>
          </div>
        ))}
      </div>
      {menu.ui}
    </div>
  );
}
