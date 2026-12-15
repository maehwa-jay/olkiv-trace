import { afterEach, expect, test, vi } from "vitest";
import { startCapture } from "./api";
import { initialCapture, useCapture } from "./capture";
import { captureBatch } from "./contracts.samples";
import type { CaptureBatch } from "./contracts";
import { startUiLog } from "./uiLog";

vi.mock("./api", () => ({ listNics: vi.fn(), startCapture: vi.fn(), stopCapture: vi.fn() }));

const first: CaptureBatch = captureBatch;
const second: CaptureBatch = {
  ...first,
  batch: first.batch + 1,
  packets: first.packets.map((packet) => ({ ...packet, seq: packet.seq + 100 })),
};

let end = () => {};
afterEach(() => end());

async function start(log: string[], limit?: number) {
  useCapture.setState({ ...initialCapture, draft: { ...initialCapture.draft, port: "45127" } });
  end = startUiLog(log, limit);
  vi.mocked(startCapture).mockResolvedValueOnce(7);
  await useCapture.getState().start();
  return vi.mocked(startCapture).mock.lastCall![1];
}

test("each batch is logged once, with only its own packets", async () => {
  const log: string[] = [];
  const deliver = await start(log);
  expect(log).toEqual([]);
  deliver(first);
  useCapture.getState().select(first.packets[0]!);
  deliver(second);
  const entries = [first, second].map(({ packets, ...latest }) => ({ latest, packets }));
  expect(log.map((line) => JSON.parse(line))).toEqual(entries);
});

test("the log ends at its limit and says so", async () => {
  const { packets, ...latest } = first;
  const log: string[] = [];
  const deliver = await start(log, JSON.stringify({ latest, packets }).length);
  for (const batch of [first, second, second]) deliver(batch);
  expect(log).toHaveLength(2);
  expect(log[1]).toBe('{"full":true}');
});
