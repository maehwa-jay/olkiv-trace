import { create } from "zustand";
import { captureStatus, useCapture } from "./capture";
import type { CaptureStatus } from "./capture";
import type {
  EventLog,
  LoggedEvent,
  PingSample,
  PortOutcome,
  PortResult,
  TraceEvent,
} from "./contracts";
import { useReach } from "./reach";

/** The newest events kept. Rust refuses a longer log. */
export const MAX_EVENTS = 500;
/** Checksum errors are logged at most this often while they go on. */
export const D1_ERROR_INTERVAL_MS = 10_000;

export type EventKind = "CONNECTION" | "RECEPTION" | "REPLY" | "ERROR";
export const eventKinds: readonly EventKind[] = ["CONNECTION", "RECEPTION", "REPLY", "ERROR"];

export const kindOf: Record<TraceEvent["code"], EventKind> = {
  ADAPTER_LOST: "CONNECTION",
  ADAPTER_BACK: "CONNECTION",
  CAPTURE_HELD: "CONNECTION",
  CAPTURE_RESUMED: "CONNECTION",
  CAPTURE_STARTED: "RECEPTION",
  CAPTURE_STOPPED: "RECEPTION",
  UDP_FIRST: "RECEPTION",
  VALID_D1: "RECEPTION",
  UDP_STOPPED: "RECEPTION",
  NO_VALID_D1: "RECEPTION",
  PING_REPLIED: "REPLY",
  PING_NO_REPLY: "REPLY",
  TCP_PORT: "REPLY",
  D1_ERRORS: "ERROR",
  PERMISSION_DENIED: "ERROR",
  CAPTURE_FAILED: "ERROR",
  START_REFUSED: "ERROR",
  PING_SEND_FAILED: "ERROR",
};

/** What the event log compares from one change of the stores to the next. */
export interface Facts {
  status: CaptureStatus;
  provider: "DIRECT_UDP" | "PCAP";
  interface: string | null;
  receivedPackets: number;
  checksumErrors: number;
  /** The code of the error of a failed capture or of a refused start. */
  failure: string | null;
  /** A start was refused, so there is no capture. */
  refused: boolean;
  ping: { scanId: number; address: string; samples: readonly PingSample[] } | null;
  tcp: { scanId: number; address: string; results: readonly PortResult[] } | null;
}

/** What detection remembers apart from the last facts. */
export interface Memory {
  /** When checksum errors were last logged in this capture. */
  d1ErrorsAt: number | null;
}

export const freshMemory: Memory = { d1ErrorsAt: null };

type CaptureState = ReturnType<typeof useCapture.getState>;
type ReachState = ReturnType<typeof useReach.getState>;

export function factsFrom(capture: CaptureState, reach: Pick<ReachState, "ping" | "tcp">): Facts {
  const { run, error, draft, live } = capture;
  const { latest } = live;
  const source = run?.request.source;
  const streams = latest?.metrics.streams ?? [];
  let failure: string | null = null;
  if (latest?.stats.state === "FAILED") failure = latest.stats.error.code;
  else if (!run && error) failure = error.code;
  const { ping, tcp } = reach;
  return {
    status: captureStatus({ ...capture, latest }),
    provider: source?.provider ?? draft.provider,
    interface: source ? source.interface : draft.interface || null,
    receivedPackets: latest?.stats.receivedPackets ?? 0,
    checksumErrors:
      streams.reduce((sum, stream) => sum + stream.checksumErrors, 0) +
      (latest?.metrics.unattributedChecksumErrors ?? 0),
    failure,
    refused: !run && error !== null,
    ping: ping && { scanId: ping.scanId, address: ping.address, samples: ping.samples },
    tcp: tcp && { scanId: tcp.scanId, address: tcp.address, results: tcp.results },
  };
}

/** The states in which a capture runs and receives, or waits for packets. */
const receiving: readonly CaptureStatus[] = ["WAITING", "CAPTURING", "NO_VALID_D1", "STALE"];

const pingClass = (sample: PingSample) => (sample.status === "INTERRUPTED" ? null : sample.status);

function pingEvent(address: string, sample: PingSample): TraceEvent | null {
  switch (sample.status) {
    case "REPLIED":
      return { code: "PING_REPLIED", address, rttMs: sample.rttMs };
    case "NO_REPLY":
      return { code: "PING_NO_REPLY", address };
    case "SEND_FAILED":
      return { code: "PING_SEND_FAILED", address, osError: sample.osError };
    default:
      return null;
  }
}

/**
 * The events between two states of the stores. Each change is logged once, when it begins:
 * a state that lasts adds nothing. `prev` is `null` for the first look, which logs nothing.
 */
export function detect(
  prev: Facts | null,
  next: Facts,
  memory: Memory,
  now: number,
): { events: TraceEvent[]; memory: Memory } {
  if (!prev) return { events: [], memory };
  const events: TraceEvent[] = [];
  let { d1ErrorsAt } = memory;
  const name = next.interface ?? "unknown";

  if (next.status !== prev.status) {
    if (receiving.includes(next.status)) {
      if (prev.status === "DISCONNECTED") events.push({ code: "ADAPTER_BACK", name });
      if (prev.status === "HELD") events.push({ code: "CAPTURE_RESUMED" });
    }
    if (prev.receivedPackets === 0 && next.receivedPackets > 0 && next.status !== "STARTING") {
      events.push({ code: "UDP_FIRST" });
    }
    switch (next.status) {
      case "STARTING":
        d1ErrorsAt = null;
        events.push({ code: "CAPTURE_STARTED", provider: next.provider, interface: next.interface });
        break;
      case "STOPPED":
        events.push({ code: "CAPTURE_STOPPED" });
        break;
      case "CAPTURING":
        events.push({ code: "VALID_D1" });
        break;
      case "NO_VALID_D1":
        events.push({ code: "NO_VALID_D1" });
        break;
      case "STALE":
        events.push({ code: "UDP_STOPPED" });
        break;
      case "HELD":
        events.push({ code: "CAPTURE_HELD" });
        break;
      case "DISCONNECTED":
        events.push({ code: "ADAPTER_LOST", name });
        break;
      case "PERMISSION_DENIED":
        events.push({ code: "PERMISSION_DENIED" });
        break;
      case "FAILED": {
        const error = next.failure ?? "UNKNOWN";
        events.push(next.refused ? { code: "START_REFUSED", error } : { code: "CAPTURE_FAILED", error });
        break;
      }
      default:
        break;
    }
  } else if (prev.receivedPackets === 0 && next.receivedPackets > 0) {
    events.push({ code: "UDP_FIRST" });
  }

  // A new capture counts from zero, so only a rise within one capture is new.
  if (next.status !== "STARTING" && next.checksumErrors > prev.checksumErrors) {
    if (d1ErrorsAt === null || now - d1ErrorsAt >= D1_ERROR_INTERVAL_MS) {
      events.push({ code: "D1_ERRORS", count: next.checksumErrors });
      d1ErrorsAt = now;
    }
  }

  if (next.ping) {
    const { scanId, address, samples } = next.ping;
    const before = prev.ping?.scanId === scanId ? prev.ping.samples : [];
    let last = before.map(pingClass).filter((value) => value !== null).at(-1) ?? null;
    for (const sample of samples.slice(before.length)) {
      const current = pingClass(sample);
      if (current === null || current === last) continue;
      last = current;
      const event = pingEvent(address, sample);
      if (event) events.push(event);
    }
  }

  if (next.tcp) {
    const { scanId, address, results } = next.tcp;
    const before = prev.tcp?.scanId === scanId ? prev.tcp.results.length : 0;
    for (const result of results.slice(before)) {
      if (result.status === "NOT_CHECKED") continue;
      const outcome: PortOutcome = result.status;
      events.push({ code: "TCP_PORT", address, port: result.port, outcome });
    }
  }

  return { events, memory: { d1ErrorsAt } };
}

interface EventsStore extends EventLog {
  /** The kinds on screen. */
  shown: readonly EventKind[];
  record(events: TraceEvent[], unixMillis: number): void;
  clear(): void;
  toggle(kind: EventKind): void;
}

export const initialEvents = {
  entries: [],
  dropped: 0,
  shown: eventKinds,
} satisfies Partial<EventsStore>;

export const useEvents = create<EventsStore>()((set) => ({
  ...initialEvents,

  record(events, unixMillis) {
    if (events.length === 0) return;
    set(({ entries, dropped }) => {
      const all = [...entries, ...events.map((event): LoggedEvent => ({ unixMillis, event }))];
      const over = Math.max(0, all.length - MAX_EVENTS);
      return { entries: all.slice(over), dropped: dropped + over };
    });
  },

  clear() {
    set({ entries: [], dropped: 0 });
  },

  toggle(kind) {
    set(({ shown }) => ({
      shown: shown.includes(kind) ? shown.filter((k) => k !== kind) : [...shown, kind],
    }));
  },
}));

/** The log as it is saved with a diagnosis. */
export const eventLog = (): EventLog => {
  const { entries, dropped } = useEvents.getState();
  return { entries, dropped };
};

/**
 * Watches the capture and the ping and port checks, and logs their changes. Reads what the
 * stores already hold and sends nothing. Returns a function that stops watching.
 */
export function startEventLog(clock: () => number = Date.now): () => void {
  let prev: Facts | null = null;
  let memory = freshMemory;
  const look = () => {
    const next = factsFrom(useCapture.getState(), useReach.getState());
    const now = clock();
    const found = detect(prev, next, memory, now);
    prev = next;
    memory = found.memory;
    useEvents.getState().record(found.events, now);
  };
  look();
  const unsubscribeCapture = useCapture.subscribe(look);
  const unsubscribeReach = useReach.subscribe(look);
  return () => {
    unsubscribeCapture();
    unsubscribeReach();
  };
}
