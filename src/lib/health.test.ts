import { expect, test } from "vitest";
import type { Run, View } from "./capture";
import { captureBatch } from "./contracts.samples";
import type { CaptureBatch } from "./contracts";
import { healthCounters, healthSteps, permission, skipReasons } from "./health";
import { emptyHistory } from "./packets";

const { packets: _, ...latest }: CaptureBatch = captureBatch;
const view = (stats: Partial<CaptureBatch["stats"]>, evicted = 0): View => ({
  latest: { ...latest, omittedPackets: 4, stats: { ...latest.stats, ...stats } as typeof latest.stats },
  history: { ...emptyHistory, evicted },
  rates: [],
});
const skippedFrames = { fragmented: 1, truncated: 2, malformed: 3, ipv6: 4, otherProtocol: 5 };

const run = (provider: "DIRECT_UDP" | "PCAP", sessionId: number | null): Run => ({
  request: {
    source:
      provider === "PCAP"
        ? { provider, interface: "en7", filter: null, promiscuous: true }
        : { provider, interface: null, address: "0.0.0.0", port: 45127 },
    expectedRate: null,
  },
  sessionId,
  phase: sessionId === null ? "STARTING" : "RUNNING",
});

test("what is unknown is neither zero nor missing", () => {
  const unknown = healthCounters(view({ kernelDrops: null, skippedFrames: null }));
  expect(unknown).toMatchObject({ kernelDrops: null, skipped: null });
  const known = healthCounters(view({ kernelDrops: 0, queueDrops: 3, skippedFrames }, 7));
  expect(known).toMatchObject({ kernelDrops: 0, queueDrops: 3, evicted: 7, omitted: 4 });
  expect(skipReasons.map((reason) => known.skipped![reason])).toEqual([1, 2, 3, 4, 5]);
  // Before any capture there is no count at all, also not of the list.
  const none = healthCounters({ latest: null, history: emptyHistory, rates: [] });
  expect(Object.values(none)).toEqual(Array(6).fill(undefined));
});

test("a permission counts as granted only after macOS has opened the capture", () => {
  const refused = { code: "PERMISSION_DENIED" } as const;
  expect(permission("PCAP", "IDLE", null, null)).toBe("NOT_ASKED");
  expect(permission("PCAP", "STARTING", run("PCAP", null), null)).toBe("NOT_ASKED");
  expect(permission("PCAP", "WAITING", run("PCAP", 7), null)).toBe("GRANTED");
  expect(permission("PCAP", "PERMISSION_DENIED", null, refused)).toBe("REFUSED");
  expect(permission("PCAP", "PERMISSION_DENIED", run("PCAP", 7), null)).toBe("REFUSED");
  expect(permission("DIRECT_UDP", "WAITING", run("DIRECT_UDP", 7), null)).toBe("NOT_NEEDED");
  const port = { code: "BIND_FAILED", reason: "PERMISSION_DENIED", osError: 13 } as const;
  expect(permission("DIRECT_UDP", "FAILED", null, port)).toBe("REFUSED");
});

test("the steps fit the capture method, the filter and the stated point", () => {
  const direct = { provider: "DIRECT_UDP", filtered: false } as const;
  const passive = { provider: "PCAP", filtered: true } as const;
  expect(healthSteps("PERMISSION_DENIED", passive, null, null)).toEqual([
    "GRANT_CAPTURE_ACCESS",
    "USE_DIRECT_UDP",
  ]);
  expect(healthSteps("WAITING", direct, null, null)).toEqual([
    "KEEP_WAITING",
    "CHECK_SENDER_OUTPUT",
    "SEND_TO_THIS_MAC",
    "CHECK_FIREWALL",
  ]);
  expect(healthSteps("WAITING", passive, "SWITCH_PORT", null)).toEqual([
    "KEEP_WAITING",
    "USE_MIRROR_OR_TAP",
    "CHECK_SENDER_OUTPUT",
    "CHECK_PORT_FILTER",
  ]);
  expect(healthSteps("WAITING", { ...passive, filtered: false }, "TAP", null)).toEqual([
    "KEEP_WAITING",
    "CHECK_SENDER_OUTPUT",
  ]);
  const gone = ["CONNECT_ADAPTER", "CHECK_CABLE", "START_CAPTURE"];
  expect(healthSteps("DISCONNECTED", direct, null, null)).toEqual(gone);
  const error = { code: "INTERFACE_NOT_FOUND", name: "en7" } as const;
  expect(healthSteps("FAILED", passive, null, error)).toEqual(gone);
  expect(healthSteps("FAILED", passive, null, { code: "INVALID_PORT" })).toEqual([]);
  expect(healthSteps("CAPTURING", direct, null, null)).toEqual([]);
});
