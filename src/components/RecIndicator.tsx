import { useReplay } from "../lib/replay";

// Kleiner roter Punkt "REC", solange der Replay-Puffer läuft
export function RecIndicator({ onClick }: { onClick?: () => void }) {
  const s = useReplay();
  if (!s?.running) return null;
  return (
    <button className="rec-indicator" title="Replay-Puffer läuft" onClick={onClick}>
      <span className="dot rec" />
      {s.saving ? "Speichert" : "REC"}
    </button>
  );
}
