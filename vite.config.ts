import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";
import tauri from "./src-tauri/tauri.conf.json" with { type: "json" };

export default defineConfig({
  plugins: [react()],
  // WKWebView on macOS 13, the minimum version in tauri.conf.json.
  build: { target: "safari16" },
  // The UI tests run under the same policy as the app.
  preview: { headers: { "Content-Security-Policy": tauri.app.security.csp } },
  test: { environment: "jsdom", include: ["src/**/*.test.{ts,tsx}"] },
});
