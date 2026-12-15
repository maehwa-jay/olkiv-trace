import { readdirSync, readFileSync } from "node:fs";
import { afterEach, expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { CaptureBatch } from "./contracts";
import { demoInvoke, simulatedD1, startDemoCapture } from "./demo";
import { stores } from "./uiLog";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(), Channel: vi.fn() }));
afterEach(() => vi.useRealTimers());

const never = () => Promise.reject(new Error("the native side was asked"));

test("the simulated bytes hold the simulated frame", () => {
  for (const second of [0, 0.1, 1.7, 33]) {
    for (const camera of [0, 1, 255]) {
      const { hex, frame } = simulatedD1(camera, second);
      const bytes = hex.match(/../g)!.map((byte) => parseInt(byte, 16));
      expect(bytes).toHaveLength(29);
      expect(bytes.reduce((sum, byte) => sum + byte, 0) % 256).toBe(0x40);
      const unsigned = (at: number) => bytes[at]! * 65536 + bytes[at + 1]! * 256 + bytes[at + 2]!;
      const signed = (at: number) => unsigned(at) - (bytes[at]! > 127 ? 16777216 : 0);
      expect(frame).toEqual({
        cameraId: bytes[1],
        panDeg: signed(2) / 32768,
        tiltDeg: signed(5) / 32768,
        rollDeg: signed(8) / 32768,
        xMm: signed(11) / 64,
        yMm: signed(14) / 64,
        zMm: signed(17) / 64,
        zoomRaw: unsigned(20),
        focusRaw: unsigned(23),
        spare: [bytes[26], bytes[27]],
        checksum: bytes[28],
      });
    }
  }
});

test("a simulated capture is marked, counts right and ends for good", async () => {
  vi.useFakeTimers();
  const batches: CaptureBatch[] = [];
  const source = { provider: "DIRECT_UDP", address: "0.0.0.0", port: 9, interface: null } as const;
  startDemoCapture({ source, expectedRate: null }, (batch) => batches.push(batch));
  vi.advanceTimersByTime(500);
  await demoInvoke("stop_capture", never);
  vi.advanceTimersByTime(500);
  expect(batches.map(({ batch }) => batch)).toEqual([1, 2, 3, 4, 5, 6]);
  expect(batches.map(({ last }) => last)).toEqual([false, false, false, false, false, true]);
  const packets = batches.flatMap((batch) => batch.packets);
  expect(packets).toHaveLength(60);
  expect(new Set(packets.map(({ flow }) => flow.capturePoint))).toEqual(new Set(["demo"]));
  expect(batches.at(-1)!.stats).toMatchObject({ state: "STOPPED", receivedPackets: 60 });
  await expect(demoInvoke("stop_capture", never)).rejects.toMatchObject({
    code: "SESSION_NOT_FOUND",
  });
});

test("no command that touches a file, this Mac or the network is passed on", async () => {
  const source = readFileSync("src-tauri/build.rs", "utf8");
  const commands = [...source.matchAll(/"([a-z]+(?:_[a-z]+)*)"/g)].map(([, name]) => name!);
  expect(commands.length).toBeGreaterThan(30);
  const asked: string[] = [];
  for (const command of commands) {
    const native = async () => void asked.push(command);
    await demoInvoke(command, native).catch(() => {});
  }
  expect(asked.sort()).toEqual(["app_info", "diagnose"]);
  for (const command of ["start_relay", "apply_change", "apply_secondary", "start_scan"]) {
    await expect(demoInvoke(command, never)).rejects.toEqual({ code: "NOT_IN_DEMO" });
  }
  expect(invoke).not.toHaveBeenCalled();
});

test("the list of stores is complete", () => {
  const found = readdirSync("src", { recursive: true, encoding: "utf8" })
    .filter((file) => /\.tsx?$/.test(file) && !file.includes(".test."))
    .flatMap((file) => [...readFileSync(`src/${file}`, "utf8").matchAll(/(\w+) = create</g)])
    .map(([, name]) => name);
  expect(Object.keys(stores).sort()).toEqual(found.sort());
});
