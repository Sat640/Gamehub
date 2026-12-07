import { createContext, useContext, useEffect, type ReactNode } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import type { Appearance, TileConfig } from "./api";
import { useSettings } from "./useSettings";

export const DEFAULT_TILES: TileConfig[] = [
  { id: "games", visible: true, span: 8 },
  { id: "clips", visible: true, span: 4 },
  { id: "music", visible: true, span: 6 },
  { id: "discord", visible: true, span: 3 },
  { id: "programs", visible: true, span: 3 },
];

export const DEFAULT_APPEARANCE: Appearance = {
  background: "preset:ember",
  dim: 45,
  blur: 0,
  accent: "#f2913d",
  tileOpacity: 78,
  showHero: true,
  tiles: DEFAULT_TILES,
};

export const ACCENTS = ["#f2913d", "#e5484d", "#e54d9a", "#9b6cf0", "#4f7ef0", "#2bb5c9", "#4fb477", "#d9b23b"];

/** Eingebaute Hintergründe (CSS). "glow" nimmt die Akzentfarbe auf. */
export const PRESETS: { id: string; name: string; css: string }[] = [
  {
    id: "ember",
    name: "Glut",
    css: "radial-gradient(1200px 700px at 8% 110%, color-mix(in srgb, var(--accent) 34%, transparent), transparent 60%), radial-gradient(900px 600px at 100% -10%, rgba(80, 110, 190, 0.18), transparent 60%), linear-gradient(180deg, #121316, #0c0d10)",
  },
  {
    id: "midnight",
    name: "Mitternacht",
    css: "radial-gradient(1000px 700px at 85% 0%, rgba(70, 100, 220, 0.35), transparent 60%), radial-gradient(800px 600px at 0% 100%, rgba(40, 60, 140, 0.35), transparent 60%), linear-gradient(160deg, #0b1020, #070912)",
  },
  {
    id: "aurora",
    name: "Polarlicht",
    css: "radial-gradient(900px 500px at 20% 0%, rgba(40, 200, 150, 0.28), transparent 60%), radial-gradient(900px 600px at 90% 30%, rgba(60, 120, 220, 0.25), transparent 60%), radial-gradient(700px 500px at 60% 110%, rgba(140, 80, 220, 0.25), transparent 60%), linear-gradient(180deg, #0a1214, #080b10)",
  },
  {
    id: "synth",
    name: "Neon",
    css: "radial-gradient(900px 600px at 100% 100%, rgba(240, 70, 160, 0.32), transparent 60%), radial-gradient(900px 600px at 0% 0%, rgba(120, 70, 240, 0.32), transparent 60%), linear-gradient(135deg, #130b1d, #0b0812)",
  },
  {
    id: "forest",
    name: "Wald",
    css: "radial-gradient(1000px 700px at 0% 100%, rgba(70, 150, 90, 0.3), transparent 60%), radial-gradient(800px 500px at 100% 0%, rgba(160, 140, 60, 0.18), transparent 60%), linear-gradient(180deg, #0e1410, #090c0a)",
  },
  { id: "graphite", name: "Schlicht", css: "linear-gradient(180deg, #131417, #0f1012)" },
];

/** "#f2913d" -> "242 145 61" */
function rgb(hex: string) {
  const n = parseInt(hex.slice(1), 16);
  return `${(n >> 16) & 255} ${(n >> 8) & 255} ${n & 255}`;
}

const Ctx = createContext<Appearance>(DEFAULT_APPEARANCE);

/** Stellt das Aussehen bereit und setzt die CSS-Variablen (Akzentfarbe, Transparenz). */
export function AppearanceProvider({ children, overlay }: { children: ReactNode; overlay?: boolean }) {
  const { settings } = useSettings();
  const a = { ...DEFAULT_APPEARANCE, ...(settings?.appearance ?? {}) };
  if (!a.tiles?.length) a.tiles = DEFAULT_TILES;

  useEffect(() => {
    const root = document.documentElement.style;
    root.setProperty("--accent", a.accent);
    root.setProperty("--accent-rgb", rgb(a.accent));
    // Im Overlay etwas deckender, damit man vor dem Spiel gut lesen kann
    const alpha = overlay ? Math.max(a.tileOpacity, 82) : a.tileOpacity;
    root.setProperty("--tile-alpha", String(alpha / 100));
  }, [a.accent, a.tileOpacity, overlay]);

  return <Ctx.Provider value={a}>{children}</Ctx.Provider>;
}

export const useAppearance = () => useContext(Ctx);

/** Hintergrund des Hauptfensters: Verlauf oder eigenes Bild, mit Abdunkeln und Unschärfe */
export function Backdrop() {
  const a = useAppearance();
  const preset = a.background.startsWith("preset:") ? PRESETS.find((p) => `preset:${p.id}` === a.background) : null;
  const image = !a.background.startsWith("preset:") && a.background ? convertFileSrc(a.background) : null;
  return (
    <div className="backdrop" aria-hidden>
      {image ? (
        <div
          className="backdrop-img"
          style={{ backgroundImage: `url("${image}")`, filter: a.blur ? `blur(${a.blur}px)` : undefined, inset: a.blur ? -a.blur * 2 : 0 }}
        />
      ) : (
        <div className="backdrop-img" style={{ background: (preset ?? PRESETS[0]).css }} />
      )}
      <div className="backdrop-dim" style={{ opacity: image ? a.dim / 100 : 0 }} />
      <div className="backdrop-noise" />
    </div>
  );
}
