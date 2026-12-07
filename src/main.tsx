import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { MainApp } from "./apps/MainApp";
import { OverlayApp } from "./apps/OverlayApp";
import { WidgetApp } from "./apps/WidgetApp";
import { EditorApp } from "./apps/EditorApp";
import "./styles.css";

// Rechtsklick-Menü des Browsers ausblenden (außer in Textfeldern), damit es sich wie eine App anfühlt
document.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea")) e.preventDefault();
});

// Alle Fenster laden dieselbe Seite. Am Fensternamen erkennen wir, was angezeigt wird.
const label = getCurrentWindow().label;
const clip = new URLSearchParams(location.search).get("clip");
const root =
  label === "overlay" ? (
    <OverlayApp />
  ) : label === "editor" && clip ? (
    <EditorApp clipPath={clip} />
  ) : label.startsWith("widget-") ? (
    <WidgetApp id={label.slice(7)} />
  ) : (
    <MainApp />
  );

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(<React.StrictMode>{root}</React.StrictMode>);
