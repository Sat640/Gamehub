import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// Rechtsklick-Menü des Browsers ausblenden (außer in Textfeldern), damit es sich wie eine App anfühlt
document.addEventListener("contextmenu", (e) => {
  const t = e.target as HTMLElement;
  if (!t.closest("input, textarea")) e.preventDefault();
});

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
