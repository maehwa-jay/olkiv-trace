import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // WKWebView on macOS 13, the minimum version in tauri.conf.json.
  build: { target: "safari16" },
  test: { environment: "jsdom", include: ["src/**/*.test.{ts,tsx}"] },
});
