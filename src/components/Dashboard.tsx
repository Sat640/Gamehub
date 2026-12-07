import { ArrowUpRight } from "lucide-react";
import { widgetById, type WidgetId } from "../widgets/registry";
import { useAppearance } from "../lib/appearance";
import { Hero } from "./Hero";

// Übersicht mit allen Kacheln. Wird im Hauptfenster und im Overlay benutzt.
// Reihenfolge, Sichtbarkeit und Breite kommen aus "Anpassen".
export function Dashboard({ onOpen, hero = true }: { onOpen: (id: WidgetId) => void; hero?: boolean }) {
  const a = useAppearance();
  const tiles = a.tiles.filter((t) => t.visible && widgetById(t.id));

  return (
    <div className="dashboard">
      {hero && a.showHero && <Hero onOpen={onOpen} />}
      {tiles.map((t, i) => {
        const w = widgetById(t.id)!;
        const Icon = w.icon;
        return (
          <section
            key={w.id}
            className={`tile tile-${w.id}`}
            style={{ gridColumn: `span ${t.span}`, ["--hue" as string]: w.hue, animationDelay: `${i * 40}ms` }}
            onClick={() => onOpen(w.id)}
          >
            <header className="tile-head">
              <span className="tile-icon">
                <Icon size={14} strokeWidth={2} />
              </span>
              <h3>{w.title}</h3>
              <span className="tile-expand" title="Öffnen">
                <ArrowUpRight size={14} />
              </span>
            </header>
            <div className="tile-body">
              <w.Tile />
            </div>
          </section>
        );
      })}
      {tiles.length === 0 && (
        <div className="empty" style={{ gridColumn: "span 12" }}>
          Alle Kacheln sind ausgeblendet. Über „Anpassen“ (Pinsel oben rechts) kannst du sie wieder einblenden.
        </div>
      )}
    </div>
  );
}
