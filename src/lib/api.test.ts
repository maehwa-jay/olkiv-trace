import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { createProfile, startCapture, stopCapture } from "./api";
import { captureBatch, captureRequests } from "./contracts.samples";
import type { CaptureBatch } from "./contracts";

afterEach(clearMocks);

/** Starts a capture against a fake native side and returns what it was asked. */
async function start(onBatch: (batch: CaptureBatch) => void) {
  const calls: { command: string; args: unknown }[] = [];
  let channelId = 0;
  mockIPC((command, args) => {
    calls.push({ command, args });
    if (command !== "start_capture") return null;
    channelId = (args as { onBatch: { id: number } }).onBatch.id;
    return 7;
  });
  const sessionId = await startCapture(captureRequests[0]!, onBatch);
  let index = 0;
  const deliver = (message: CaptureBatch) =>
    (
      window as unknown as {
        __TAURI_INTERNALS__: { runCallback(id: number, data: unknown): void };
      }
    ).__TAURI_INTERNALS__.runCallback(channelId, { message, index: index++ });
  return { calls, deliver, sessionId };
}

test("every batch except the last is acknowledged after it was handled", async () => {
  const handled: number[] = [];
  const { calls, deliver, sessionId } = await start((batch) => handled.push(batch.batch));
  expect(sessionId).toBe(7);
  expect(calls[0]).toMatchObject({
    command: "start_capture",
    args: { request: captureRequests[0] },
  });

  deliver({ ...captureBatch, batch: 1, last: false });
  deliver({ ...captureBatch, batch: 2, last: true });
  expect(handled).toEqual([1, 2]);
  expect(calls.slice(1)).toEqual([
    {
      command: "ack_batch",
      args: { sessionId: captureBatch.stats.sessionId, batch: 1 },
    },
  ]);
});

test("a batch is acknowledged even when its handler throws", async () => {
  const { calls, deliver } = await start(() => {
    throw new Error("broken view");
  });
  // Tauri rethrows the error of a handler in a microtask, so that it is still reported.
  const rethrow = vi.fn<(task: () => void) => void>();
  vi.stubGlobal("queueMicrotask", rethrow);
  deliver({ ...captureBatch, last: false });
  vi.unstubAllGlobals();
  expect(rethrow.mock.calls[0]?.[0]).toThrow("broken view");
  expect(calls.map((call) => call.command)).toEqual(["start_capture", "ack_batch"]);
});

test("typed errors pass through and anything else gets a code", async () => {
  const notFound = { code: "SESSION_NOT_FOUND", sessionId: 3 };
  const reject = vi.fn().mockRejectedValueOnce(notFound).mockRejectedValueOnce("invalid args");
  mockIPC(() => reject());
  await expect(stopCapture(3)).rejects.toEqual(notFound);
  await expect(createProfile({})).rejects.toEqual({
    code: "IPC_FAILED",
    detail: "invalid args",
  });
});
