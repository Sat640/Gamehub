import { useEffect, useState } from "react";
import { Portal } from "./ContextMenu";

// Kleiner Dialog mit einem Textfeld (z. B. zum Umbenennen).
export function PromptDialog({
  title,
  initial,
  hint,
  onSubmit,
  onClose,
}: {
  title: string;
  initial: string;
  hint?: string;
  onSubmit: (value: string) => void;
  onClose: () => void;
}) {
  const [value, setValue] = useState(initial);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  return (
    <Portal>
      <div
        className="dialog-backdrop"
        onMouseDown={(e) => {
          if (e.target === e.currentTarget) onClose();
        }}
      >
        <form
          className="dialog"
          onSubmit={(e) => {
            e.preventDefault();
            onSubmit(value);
            onClose();
          }}
        >
          <h2>{title}</h2>
          <input className="input" autoFocus value={value} onChange={(e) => setValue(e.target.value)} onFocus={(e) => e.target.select()} />
          {hint && <p className="dialog-hint">{hint}</p>}
          <div className="dialog-actions">
            <button type="button" className="btn" onClick={onClose}>
              Abbrechen
            </button>
            <button type="submit" className="btn btn-primary">
              Speichern
            </button>
          </div>
        </form>
      </div>
    </Portal>
  );
}
