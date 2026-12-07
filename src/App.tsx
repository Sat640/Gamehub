import { useState } from "react";
import { Titlebar } from "./components/Titlebar";
import { Sidebar, type PageId } from "./components/Sidebar";
import { Placeholder } from "./pages/Placeholder";
import { SettingsPage } from "./pages/SettingsPage";

export default function App() {
  const [page, setPage] = useState<PageId>("games");

  return (
    <div className="app">
      <Titlebar />
      <div className="body">
        <Sidebar active={page} onSelect={setPage} />
        <main className="content">
          {page === "games" && (
            <Placeholder title="Spiele" text="Hier erscheinen deine installierten Spiele (Steam, Epic, EA, Ubisoft, Riot)." stage={2} />
          )}
          {page === "music" && (
            <Placeholder title="Musik" text="Lokaler Musik-Player und Spotify-Steuerung." stage={3} />
          )}
          {page === "discord" && (
            <Placeholder title="Discord" text="Status anzeigen und Discord starten." stage={3} />
          )}
          {page === "programs" && (
            <Placeholder title="Programme" text="Schnellstart-Leiste für deine Programme." stage={3} />
          )}
          {page === "clips" && (
            <Placeholder title="Clips" text="Replay-Puffer, Clip-Galerie und Editor." stage={4} />
          )}
          {page === "settings" && <SettingsPage />}
        </main>
      </div>
    </div>
  );
}
