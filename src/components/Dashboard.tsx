import { Maximize2 } from "lucide-react";
import { widgets, type WidgetId } from "../widgets/registry";

// Übersicht mit allen Kacheln. Wird im Hauptfenster und im Overlay benutzt.
export function Dashboard({ onOpen }: { onOpen: (id: WidgetId) => void }) {
  return (
    <div className="dashboard">
      {widgets.map((w) => {
        const Icon = w.icon;
        return (
          <section
            key={w.id}
            className="tile"
            style={{ gridColumn: `span ${w.span}` }}
            onClick={() => onOpen(w.id)}
          >
            <header className="tile-head">
              <Icon size={15} strokeWidth={1.75} />
              <h3>{w.title}</h3>
              <Maximize2 className="tile-expand" size={13} />
            </header>
            <div className="tile-body">
              <w.Tile />
            </div>
          </section>
        );
      })}
    </div>
  );
}
