import { useEffect, useState } from "react";
import { api } from "../lib/api";

// Wandelt den Tastencode des Browsers in die Schreibweise um, die Rust versteht.
function keyName(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (/^F\d{1,2}$/.test(code)) return code;
  if (/^Numpad\d$/.test(code)) return code;
  if (["Space", "Insert", "Home", "End", "PageUp", "PageDown", "Backquote"].includes(code)) return code;
  return null; // z. B. nur Alt gedrückt -> weiter warten
}

// Klick -> gewünschte Tastenkombination drücken -> fertig. Esc bricht ab.
export function HotkeyInput({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [recording, setRecording] = useState(false);

  useEffect(() => {
    if (!recording) return;
    api.suspendHotkeys(true);
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.code === "Escape") {
        setRecording(false);
        return;
      }
      const key = keyName(e.code);
      if (!key) return;
      const mods: string[] = [];
      if (e.ctrlKey) mods.push("Ctrl");
      if (e.altKey) mods.push("Alt");
      if (e.shiftKey) mods.push("Shift");
      // Ohne Zusatztaste nur F-Tasten erlauben, sonst blockiert man normale Buchstaben
      if (!mods.length && !/^F\d+$/.test(key)) return;
      onChange([...mods, key].join("+"));
      setRecording(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      api.suspendHotkeys(false);
    };
  }, [recording]);

  return (
    <div className="hotkey">
      {value && !recording && (
        <button className="link" onClick={() => onChange("")}>
          Entfernen
        </button>
      )}
      <button className={"btn hotkey-btn" + (recording ? " recording" : "")} onClick={() => setRecording(!recording)}>
        {recording ? "Tasten drücken …" : value ? <kbd>{value}</kbd> : "Aus"}
      </button>
    </div>
  );
}
