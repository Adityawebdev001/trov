import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource/red-hat-display/600.css";
import "@fontsource/red-hat-text/400.css";
import "@fontsource/red-hat-text/500.css";
import "@fontsource/red-hat-mono/400.css";
import "@fontsource/red-hat-mono/500.css";
import "./styles/app.css";
import App from "./App";

try {
  const savedMode = localStorage.getItem("trov-mode");
  if (savedMode === "dark" || savedMode === "light") {
    document.documentElement.dataset.mode = savedMode;
  }
} catch {
  // Ignore storage restrictions
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>
);
