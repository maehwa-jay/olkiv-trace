import { defineConfig } from "@playwright/test";

const PORT = 4179;

// Runs the built UI from dist/ in Chromium with a fake native side (e2e/native.ts).
export default defineConfig({
  testDir: "e2e",
  forbidOnly: true,
  reporter: "list",
  use: { baseURL: `http://127.0.0.1:${PORT}`, locale: "en-US" },
  projects: [
    { name: "1440x900", use: { viewport: { width: 1440, height: 900 } } },
    { name: "1280x800", use: { viewport: { width: 1280, height: 800 } } },
  ],
  webServer: {
    command: `npx --no-install vite preview --host 127.0.0.1 --port ${PORT} --strictPort`,
    url: `http://127.0.0.1:${PORT}`,
    reuseExistingServer: false,
  },
});
