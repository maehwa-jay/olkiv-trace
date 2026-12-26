import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { App } from "./App";
import { appInfo } from "./lib/api";

vi.mock("./lib/api", () => ({
  appInfo: vi.fn(),
  listNics: vi.fn(async () => ({ adapters: [] })),
  updateSettings: vi.fn(async () => ({ autoCheck: false, introSeen: true })),
}));

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  // jsdom has no layout.
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  );
});
afterEach(cleanup);

test("shows the version reported by the native side", async () => {
  vi.mocked(appInfo).mockResolvedValue({ version: "9.8.7", os: "macos", arch: "aarch64" });
  render(<App />);
  expect(await screen.findByText("v9.8.7 · macos aarch64")).toBeTruthy();
});

test("shows the version as unknown when the native side does not answer", async () => {
  vi.mocked(appInfo).mockRejectedValue(new Error("no ipc"));
  render(<App />);
  await vi.waitFor(() => expect(console.error).toHaveBeenCalled());
  expect(screen.getByText("version unknown")).toBeTruthy();
});
