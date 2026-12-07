import { AppWindow, Clapperboard, Gamepad2, Music2, MessagesSquare, Settings } from "lucide-react";
import type { ComponentType } from "react";

export type PageId = "games" | "music" | "discord" | "programs" | "clips" | "settings";

interface Item {
  id: PageId;
  label: string;
  icon: ComponentType<{ size?: number; strokeWidth?: number }>;
}

const main: Item[] = [
  { id: "games", label: "Spiele", icon: Gamepad2 },
  { id: "music", label: "Musik", icon: Music2 },
  { id: "discord", label: "Discord", icon: MessagesSquare },
  { id: "programs", label: "Programme", icon: AppWindow },
  { id: "clips", label: "Clips", icon: Clapperboard },
];

export function Sidebar({ active, onSelect }: { active: PageId; onSelect: (id: PageId) => void }) {
  const render = (item: Item) => {
    const Icon = item.icon;
    return (
      <button
        key={item.id}
        className={"nav-item" + (active === item.id ? " active" : "")}
        onClick={() => onSelect(item.id)}
      >
        <Icon size={16} strokeWidth={1.75} />
        <span>{item.label}</span>
      </button>
    );
  };

  return (
    <nav className="sidebar">
      <div className="nav-group">{main.map(render)}</div>
      <div className="nav-spacer" />
      <div className="nav-group">{render({ id: "settings", label: "Einstellungen", icon: Settings })}</div>
    </nav>
  );
}
