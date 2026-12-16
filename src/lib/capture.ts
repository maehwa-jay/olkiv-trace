import { create } from "zustand";
import { listNics, portOwners, startCapture, stopCapture } from "./api";
import type { CaptureCommandError, ListNicsError } from "./api";
import type {
  Adapter,
  CaptureBatch,
  CaptureRequest,
  NicInventory,
  ObservedPacket,
  PortOwner,
  SourceRequest,
} from "./contracts";
import { addPackets, emptyHistory, streamId } from "./packets";
import type { History } from "./packets";

/** The capture settings as typed, before they are checked. */
export interface Draft {
  provider: SourceRequest["provider"];
  /** BSD name. Empty means every interface for Direct UDP, and not chosen for pcap. */
  interface: string;
  /** Only for Direct UDP. */
  address: string;
  /** Optional for pcap, where empty means every UDP port. */
  port: string;
  expectedRate: string;
  /** Only for pcap. */
  promiscuous: boolean;
}

export const ANY_ADDRESS = "0.0.0.0";

const RATE_SAMPLE_MS = 500;
export const RATE_HISTORY_MS = 300_000;

/** Packets per second of each stream, by stream ID. `null` is not measured yet. */
export interface RateSample {
  atMs: number;
  pps: Record<string, number | null>;
}

/** Everything the display pause holds still. */
export interface View {
  /** Without its packets, which are in `history`. */
  latest: Omit<CaptureBatch, "packets"> | null;
  history: History;
  rates: readonly RateSample[];
}

const emptyView: View = { latest: null, history: emptyHistory, rates: [] };

export interface Run {
  request: CaptureRequest;
  /** `null` until the native side has answered. */
  sessionId: number | null;
  phase: "STARTING" | "RUNNING" | "STOPPING" | "ENDED";
}

/** The live position and counters, the selected packet, or how the capture listens. */
export type InspectorTab = "LIVE" | "PACKET" | "HEALTH";

interface CaptureStore {
  nics: NicInventory | null;
  /** Set while `nics` is missing or out of date. */
  nicsError: ListNicsError | null;
  /** When `nics` was read, on the clock of `Date.now()`. */
  nicsReadAt: number | null;
  draft: Draft;
  run: Run | null;
  /** The last start or stop that was refused. */
  error: CaptureCommandError | null;
  /** Who holds the port of a refused start. `null` unless that was asked. */
  portOwners: PortOwner[] | null;
  live: View;
  /** When the latest batch came, on the clock of `performance.now()`. */
  batchAt: number | null;
  /** The view at the time of the display pause. Capturing goes on meanwhile. */
  paused: View | null;
  selected: ObservedPacket | null;
  inspector: InspectorTab;
  /** The stream of the rate and jitter values. */
  focusedStream: string | null;

  refreshNics(): Promise<void>;
  edit(change: Partial<Draft>): void;
  start(): Promise<void>;
  stop(): Promise<void>;
  togglePause(): void;
  select(packet: ObservedPacket): void;
  showInspector(tab: InspectorTab): void;
  focusStream(id: string): void;
}

/** Returns an error for what cannot be sent. Everything else is checked by Rust. */
export function toRequest(draft: Draft): CaptureRequest | CaptureCommandError {
  const portText = draft.port.trim();
  const port = /^\d+$/.test(portText) ? Number(portText) : 0;
  const portValid = port >= 1 && port <= 65_535;
  const rateText = draft.expectedRate.trim();
  const expectedRate = rateText === "" ? null : Number(rateText);
  if (Number.isNaN(expectedRate)) return { code: "INVALID_EXPECTED_RATE" };

  if (draft.provider === "DIRECT_UDP") {
    if (!portValid) return { code: "INVALID_PORT" };
    return {
      source: {
        provider: "DIRECT_UDP",
        address: draft.address,
        port,
        interface: draft.interface || null,
      },
      expectedRate,
    };
  }
  if (portText !== "" && !portValid) return { code: "INVALID_PORT" };
  return {
    source: {
      provider: "PCAP",
      interface: draft.interface,
      filter: portText === "" ? null : `udp port ${port}`,
      promiscuous: draft.promiscuous,
    },
    expectedRate,
  };
}

function nextView(view: View, { packets, ...latest }: CaptureBatch): View {
  const lastSample = view.rates.at(-1);
  let rates = view.rates;
  if (!lastSample || latest.elapsedMs - lastSample.atMs >= RATE_SAMPLE_MS) {
    const pps = Object.fromEntries(
      latest.metrics.streams.map((stream) => [streamId(stream.key), stream.pps]),
    );
    const oldest = latest.elapsedMs - RATE_HISTORY_MS;
    rates = [...rates.filter((sample) => sample.atMs >= oldest), { atMs: latest.elapsedMs, pps }];
  }
  return { latest, history: addPackets(view.history, packets), rates };
}

export const initialCapture = {
  nics: null,
  nicsError: null,
  nicsReadAt: null,
  draft: {
    provider: "DIRECT_UDP",
    interface: "",
    address: ANY_ADDRESS,
    port: "",
    expectedRate: "",
    promiscuous: true,
  },
  run: null,
  error: null,
  portOwners: null,
  live: emptyView,
  batchAt: null,
  paused: null,
  selected: null,
  inspector: "LIVE",
  focusedStream: null,
} satisfies Partial<CaptureStore>;

export const useCapture = create<CaptureStore>()((set, get) => {
  /** Applies only while the run has not been replaced by a newer one. */
  let current = 0;

  return {
    ...initialCapture,

    async refreshNics() {
      try {
        set({ nics: await listNics(), nicsError: null, nicsReadAt: Date.now() });
      } catch (error) {
        set({ nicsError: error as ListNicsError });
      }
    },

    edit(change) {
      set(({ draft }) => ({ draft: { ...draft, ...change }, error: null, portOwners: null }));
    },

    async start() {
      const { run, draft } = get();
      if (run && run.phase !== "ENDED") return;
      const request = toRequest(draft);
      if ("code" in request) {
        set({ error: request });
        return;
      }
      const id = ++current;
      set({
        run: { request, sessionId: null, phase: "STARTING" },
        error: null,
        portOwners: null,
        live: emptyView,
        batchAt: null,
        paused: null,
        selected: null,
        // Who looks at the capture itself wants to see how it goes on.
        inspector: get().inspector === "HEALTH" ? "HEALTH" : "LIVE",
        focusedStream: null,
      });
      try {
        const sessionId = await startCapture(request, (batch) => {
          if (id !== current) return;
          set((state) => ({
            live: nextView(state.live, batch),
            batchAt: performance.now(),
            focusedStream:
              state.focusedStream ??
              batch.metrics.streams.map((stream) => streamId(stream.key))[0] ??
              null,
            // The last batch can arrive before the start or the stop has been answered.
            run: batch.last && state.run ? { ...state.run, phase: "ENDED" } : state.run,
          }));
          if (batch.last && batch.stats.state === "FAILED") {
            // A failed session keeps its place until it is stopped.
            stopCapture(batch.stats.sessionId).catch((error: unknown) =>
              console.error("releasing a failed session failed", error),
            );
          }
        });
        set(({ run }) => ({
          run: run && {
            ...run,
            sessionId,
            phase: run.phase === "STARTING" ? "RUNNING" : run.phase,
          },
        }));
      } catch (error) {
        const refused = error as CaptureCommandError;
        set({ run: null, error: refused });
        const { source } = request;
        const inUse = refused.code === "BIND_FAILED" && refused.reason === "ADDRESS_IN_USE";
        if (!inUse || source.provider !== "DIRECT_UDP") return;
        try {
          const owners = await portOwners(source.port);
          if (get().error === refused) set({ portOwners: owners });
        } catch (failure) {
          console.error("port_owners failed", failure);
        }
      }
    },

    async stop() {
      const { run } = get();
      if (run?.phase !== "RUNNING" || run.sessionId === null) return;
      set({ run: { ...run, phase: "STOPPING" }, error: null });
      try {
        await stopCapture(run.sessionId);
        set(({ run }) => ({ run: run && { ...run, phase: "ENDED" } }));
      } catch (caught) {
        const error = caught as CaptureCommandError;
        const gone = error.code === "SESSION_NOT_FOUND" || error.code === "WORKER_FAILED";
        // After any other error the capture may still be running.
        set(({ run }) => ({
          run: run && { ...run, phase: gone || run.phase === "ENDED" ? "ENDED" : "RUNNING" },
          error,
        }));
      }
    },

    togglePause() {
      set(({ paused, live }) => ({ paused: paused ? null : live }));
    },

    select(packet) {
      set({ selected: packet, inspector: "PACKET" });
    },

    showInspector(inspector) {
      set({ inspector });
    },

    focusStream(id) {
      set({ focusedStream: id });
    },
  };
});

export type CaptureStatus =
  | "IDLE"
  | "STARTING"
  | "WAITING"
  | "CAPTURING"
  | "NO_VALID_D1"
  | "STALE"
  | "HELD"
  | "DISCONNECTED"
  | "PERMISSION_DENIED"
  | "FAILED"
  | "STOPPED";

type StatusInput = Pick<CaptureStore, "run" | "error" | "nics" | "nicsError"> & {
  latest: View["latest"];
};

/** The adapter with this BSD name, or `null` when it is not there. */
export const findAdapter = (nics: NicInventory | null, name: string): Adapter | null =>
  nics?.adapters.find((adapter) => adapter.bsdName === name && adapter.present) ?? null;

/** Whether an adapter change would hold this run. Rust decides by the same rule. */
export function usesAdapter(run: Run | null, name: string): boolean {
  if (!run || run.phase === "ENDED") return false;
  const { source } = run.request;
  if (source.interface !== null) return source.interface === name;
  return source.provider === "DIRECT_UDP" && !source.address.startsWith("127.");
}

/** What to tell the user about the capture. A display pause does not change it. */
export function captureStatus(state: StatusInput): CaptureStatus {
  const { run, error, nics, nicsError, latest } = state;
  if (!run) {
    if (!error) return "IDLE";
    return error.code === "PERMISSION_DENIED" ? "PERMISSION_DENIED" : "FAILED";
  }
  if (run.phase === "STARTING") return "STARTING";
  if (run.phase === "ENDED") {
    if (latest?.stats.state !== "FAILED") return "STOPPED";
    const { code } = latest.stats.error;
    if (code === "INTERFACE_NOT_FOUND" || code === "INTERFACE_DOWN") return "DISCONNECTED";
    return code === "PERMISSION_DENIED" ? "PERMISSION_DENIED" : "FAILED";
  }
  if (latest?.stats.state === "PAUSED") return "HELD";
  const name = run.request.source.interface;
  if (name && nics && !nicsError) {
    const adapter = findAdapter(nics, name);
    if (!adapter || adapter.link === "DOWN") return "DISCONNECTED";
  }
  if (!latest || latest.stats.receivedPackets === 0) return "WAITING";
  const { streams } = latest.metrics;
  if (streams.length === 0) return "NO_VALID_D1";
  return streams.every((stream) => stream.activity === "STALE") ? "STALE" : "CAPTURING";
}

/** The status from the live state, also while the display is paused. */
export const useCaptureStatus = () =>
  useCapture((state) => captureStatus({ ...state, latest: state.live.latest }));

export const useView = () => useCapture((state) => state.paused ?? state.live);
