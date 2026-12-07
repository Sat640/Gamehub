import { useEffect, useState } from "react";
import { Portal } from "./ContextMenu";

// Kleiner Dialog mit einem Textfeld (z. B. zum Umbenennen).
export function PromptDialog({
  title,
  initial,
  hint,
  onSubmit,
  onClose,
  confirmLabel = "Speichern",
  readOnly,
  danger,
}: {
  title: string;
  initial: string;
  hint?: string;
  confirmLabel?: string;
  readOnly?: boolean;
  danger?: boolean;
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
          <input
            className="input"
            autoFocus={!readOnly}
            readOnly={readOnly}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            onFocus={(e) => !readOnly && e.target.select()}
          />
          {hint && <p className="dialog-hint">{hint}</p>}
          <div className="dialog-actions">
            <button type="button" className="btn" onClick={onClose}>
              Abbrechen
            </button>
            <button type="submit" className={"btn " + (danger ? "btn-danger" : "btn-primary")} autoFocus={readOnly}>
              {confirmLabel}
            </button>
          </div>
        </form>
      </div>
    </Portal>
  );
}
