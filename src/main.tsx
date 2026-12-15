import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { startUiLog } from "./lib/uiLog";
import "./styles/tokens.css";
import "./styles/app.css";

declare global {
  interface Window {
    /** Set only by `src-tauri/src/loopback_check.js`, which release builds do not have. */
    traceCheck?: { log: string[] };
  }
}
if (window.traceCheck) startUiLog(window.traceCheck.log);

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
