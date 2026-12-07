import type { ReactNode } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { ArrowDown, ArrowUp, Check, ImagePlus, RotateCcw } from "lucide-react";
import { api, type Appearance, type TileConfig } from "../lib/api";
import { ACCENTS, DEFAULT_APPEARANCE, DEFAULT_TILES, PRESETS } from "../lib/appearance";
import { useSettings } from "../lib/useSettings";
import { toast } from "../lib/toast";
import { widgetById } from "../widgets/registry";
import { Toggle } from "./Toggle";

const SPANS: [number, string][] = [
  [3, "Schmal"],
  [4, "Normal"],
  [6, "Halb"],
  [8, "Breit"],
  [12, "Ganze Zeile"],
];

export function AppearanceView() {
  const { settings, update } = useSettings();
  if (!settings) return null;
  const a: Appearance = { ...DEFAULT_APPEARANCE, ...settings.appearance };
  if (!a.tiles?.length) a.tiles = DEFAULT_TILES;
  const set = (patch: Partial<Appearance>) => update({ appearance: { ...a, ...patch } });
  const custom = !a.background.startsWith("preset:") && a.background;

  const chooseImage = async () => {
    const path = await open({
      title: "Hintergrundbild wählen",
      multiple: false,
      directory: false,
      filters: [{ name: "Bilder", extensions: ["jpg", "jpeg", "png", "webp", "gif", "bmp"] }],
    });
    if (!path) return;
    try {
      const stored = await api.setWallpaper(path);
      set({ background: stored });
    } catch (e) {
      toast(String(e), "error");
    }
  };

  const setTile = (i: number, patch: Partial<TileConfig>) => set({ tiles: a.tiles.map((t, j) => (j === i ? { ...t, ...patch } : t)) });
  const move = (i: number, d: number) => {
    const j = i + d;
    if (j < 0 || j >= a.tiles.length) return;
    const tiles = [...a.tiles];
    [tiles[i], tiles[j]] = [tiles[j], tiles[i]];
    set({ tiles });
  };

  return (
    <div className="settings appearance">
      <Block title="Hintergrund">
        <div className="bg-grid">
          {PRESETS.map((p) => (
            <button
              key={p.id}
              className={"bg-option" + (a.background === `preset:${p.id}` ? " on" : "")}
              onClick={() => set({ background: `preset:${p.id}` })}
            >
              <span className="bg-preview" style={{ background: p.css }} />
              <span className="bg-name">{p.name}</span>
              {a.background === `preset:${p.id}` && <Check className="bg-check" size={14} />}
            </button>
          ))}
          {custom && (
            <button className="bg-option on">
              <span className="bg-preview" style={{ backgroundImage: `url("${convertFileSrc(custom)}")` }} />
              <span className="bg-name">Eigenes Bild</span>
              <Check className="bg-check" size={14} />
            </button>
          )}
          <button className="bg-option add" onClick={chooseImage}>
            <span className="bg-preview">
              <ImagePlus size={20} />
            </span>
            <span className="bg-name">{custom ? "Anderes Bild …" : "Eigenes Bild …"}</span>
          </button>
        </div>
        {custom && (
          <div className="rows">
            <SliderRow label="Abdunkeln" value={a.dim} min={0} max={90} unit="%" onChange={(v) => set({ dim: v })} />
            <SliderRow label="Unschärfe" value={a.blur} min={0} max={40} unit="px" onChange={(v) => set({ blur: v })} />
          </div>
        )}
      </Block>

      <Block title="Akzentfarbe">
        <div className="swatches">
          {ACCENTS.map((c) => (
            <button key={c} className={"swatch" + (a.accent === c ? " on" : "")} style={{ background: c }} onClick={() => set({ accent: c })} title={c}>
              {a.accent === c && <Check size={14} />}
            </button>
          ))}
          <label className="swatch custom" title="Eigene Farbe">
            <input type="color" value={a.accent} onChange={(e) => set({ accent: e.target.value })} />
          </label>
        </div>
      </Block>

      <Block title="Kacheln">
        <div className="rows">
          <SliderRow label="Deckkraft" hint="Weniger = der Hintergrund scheint durch" value={a.tileOpacity} min={30} max={100} unit="%" onChange={(v) => set({ tileOpacity: v })} />
          <div className="row">
            <div className="row-text">
              <div className="row-label">Banner mit Spiel und Uhrzeit</div>
              <div className="row-hint">Großes Bild oben mit dem zuletzt gespielten Spiel.</div>
            </div>
            <div className="row-control">
              <Toggle checked={a.showHero} onChange={(v) => set({ showHero: v })} />
            </div>
          </div>
        </div>
        <div className="rows tile-list">
          {a.tiles.map((t, i) => {
            const w = widgetById(t.id);
            if (!w) return null;
            const Icon = w.icon;
            return (
              <div className="row" key={t.id}>
                <div className="tile-row-name">
                  <span className="tile-icon" style={{ ["--hue" as string]: w.hue }}>
                    <Icon size={14} strokeWidth={2} />
                  </span>
                  <span className={t.visible ? "" : "muted"}>{w.title}</span>
                </div>
                <div className="row-control tile-row-ctrl">
                  <select className="select" value={t.span} disabled={!t.visible} onChange={(e) => setTile(i, { span: Number(e.target.value) })}>
                    {SPANS.map(([v, l]) => (
                      <option key={v} value={v}>
                        {l}
                      </option>
                    ))}
                  </select>
                  <button className="icon-btn" title="Nach vorne" disabled={i === 0} onClick={() => move(i, -1)}>
                    <ArrowUp size={14} />
                  </button>
                  <button className="icon-btn" title="Nach hinten" disabled={i === a.tiles.length - 1} onClick={() => move(i, 1)}>
                    <ArrowDown size={14} />
                  </button>
                  <Toggle checked={t.visible} onChange={(v) => setTile(i, { visible: v })} />
                </div>
              </div>
            );
          })}
        </div>
      </Block>

      <div>
        <button className="btn" onClick={() => set({ ...DEFAULT_APPEARANCE })}>
          <RotateCcw size={14} /> Alles zurücksetzen
        </button>
      </div>
    </div>
  );
}

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="section">
      <div className="section-head">
        <h2>{title}</h2>
      </div>
      <div className="block-body">{children}</div>
    </section>
  );
}

function SliderRow({
  label,
  hint,
  value,
  min,
  max,
  unit,
  onChange,
}: {
  label: string;
  hint?: string;
  value: number;
  min: number;
  max: number;
  unit: string;
  onChange: (v: number) => void;
}) {
  return (
    <div className="row">
      <div className="row-text">
        <div className="row-label">{label}</div>
        {hint && <div className="row-hint">{hint}</div>}
      </div>
      <div className="row-control range-row">
        <input
          type="range"
          className="slider wide"
          min={min}
          max={max}
          value={value}
          style={{ ["--pct" as string]: `${((value - min) / (max - min)) * 100}%` }}
          onChange={(e) => onChange(Number(e.target.value))}
        />
        <span className="range-val">
          {value} {unit}
        </span>
      </div>
    </div>
  );
}
