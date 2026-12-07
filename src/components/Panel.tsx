import { useState, type ComponentType, type ReactNode } from "react";
import { PictureInPicture2, X } from "lucide-react";

// Große Ansicht eines Bereichs in der Mitte, der Rest wird abgedunkelt.
export function Panel({
  title,
  icon: Icon,
  onClose,
  onDetach,
  children,
}: {
  title: string;
  icon: ComponentType<{ size?: number; strokeWidth?: number }>;
  onClose: () => void;
  onDetach?: () => Promise<void> | void;
  children: ReactNode;
}) {
  const [error, setError] = useState<string | null>(null);

  return (
    <div
      className="panel-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="panel" role="dialog" aria-label={title}>
        <header className="panel-head">
          <Icon size={16} strokeWidth={1.75} />
          <h2>{title}</h2>
          <div className="spacer" />
          {onDetach && (
            <button
              className="icon-btn"
              title="Als eigenes Fenster öffnen"
              onClick={async () => {
                try {
                  await onDetach();
                  onClose();
                } catch (e) {
                  setError(String(e));
                }
              }}
            >
              <PictureInPicture2 size={15} />
            </button>
          )}
          <button className="icon-btn" title="Schließen (Esc)" onClick={onClose}>
            <X size={16} />
          </button>
        </header>
        {error && <div className="alert">{error}</div>}
        <div className="panel-body">{children}</div>
      </div>
    </div>
  );
}
