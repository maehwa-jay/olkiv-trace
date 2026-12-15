import { create } from "zustand";
import { planRelay, startRelay, stopRelay } from "./api";
import type { RelayCommandError } from "./api";
import { ANY_ADDRESS, useCapture } from "./capture";
import type { Run } from "./capture";
import type { RelayPlan, RelayStatus } from "./contracts";

/** As typed. Nothing is filled in on its own. */
export interface RelayDraft {
  sender: string;
  source: string;
  destination: string;
  destinationPort: string;
}

export interface PendingRelay {
  plan: RelayPlan;
  /** On the clock of `Date.now()`. Rust decides; this is only for the display. */
  expiresAt: number;
}

/** Web management of the XR BOX, so it never carries Free-D there. */
export const WEB_MANAGEMENT_PORT = 3000;

/**
 * The G-Ka site of `OLKIV_TRACE_Task_16_Addendum.md`. Only `loadExample` uses it, when the
 * user asks for it, and every value can be edited afterwards.
 */
export const siteExample = {
  listenAddress: "192.168.1.77",
  listenPort: "20000",
  relay: {
    sender: "192.168.1.3",
    source: "2.0.0.53",
    destination: "2.0.0.5",
    destinationPort: "20000",
  },
} as const;

interface RelayStore {
  draft: RelayDraft;
  /** The example was loaded, so its notes are shown. */
  example: boolean;
  /** Waits for the confirmation of the user. */
  pending: PendingRelay | null;
  busy: "PLANNING" | "STARTING" | "STOPPING" | null;
  error: RelayCommandError | null;

  edit(change: Partial<RelayDraft>): void;
  /** Replaces all fields, as when a profile is loaded. Starts nothing. */
  fill(draft: RelayDraft): void;
  /** Fills in fields. Starts nothing, and leaves the settings of a running capture. */
  loadExample(): void;
  /** Checks the path. Sends nothing. */
  plan(): Promise<void>;
  /** The only function that starts a relay. */
  start(): Promise<void>;
  stop(): Promise<void>;
  discard(): void;
}

export const initialRelay = {
  draft: { sender: "", source: "", destination: "", destinationPort: "" },
  example: false,
  pending: null,
  busy: null,
  error: null,
} satisfies Partial<RelayStore>;

/** Why this run cannot feed a relay, or `null` when it can. Rust checks it again. */
export function relayObstacle(
  run: Run | null,
): "NO_CAPTURE" | "PASSIVE_CAPTURE" | "LISTEN_ADDRESS_REQUIRED" | null {
  if (run?.phase !== "RUNNING") return "NO_CAPTURE";
  const { source } = run.request;
  if (source.provider !== "DIRECT_UDP") return "PASSIVE_CAPTURE";
  return source.address === ANY_ADDRESS ? "LISTEN_ADDRESS_REQUIRED" : null;
}

/** The relay of the capture on the screen. The display pause does not hold it still. */
export const useRelayStatus = (): RelayStatus | null =>
  useCapture((state) => state.live.latest?.relay ?? null);

export const useRelay = create<RelayStore>()((set, get) => {
  /** A plan counts only for the latest request, and only while nothing was edited. */
  let request = 0;

  const withdraw = () => {
    request += 1;
    const { busy } = get();
    return { pending: null, error: null, busy: busy === "PLANNING" ? null : busy };
  };

  /** Shown at once. The next batch has the same or a newer state. */
  const show = (sessionId: number, relay: RelayStatus) =>
    useCapture.setState(({ run, live }) =>
      run?.sessionId === sessionId && live.latest
        ? { live: { ...live, latest: { ...live.latest, relay } } }
        : {},
    );

  return {
    ...initialRelay,

    edit(change) {
      set({ ...withdraw(), draft: { ...get().draft, ...change } });
    },

    fill(draft) {
      set({ ...withdraw(), draft, example: false });
    },

    loadExample() {
      set({ ...withdraw(), draft: siteExample.relay, example: true });
      const { run, edit } = useCapture.getState();
      if (run && run.phase !== "ENDED") return;
      const { listenAddress: address, listenPort: port } = siteExample;
      edit({ provider: "DIRECT_UDP", interface: "", address, port });
    },

    async plan() {
      if (get().busy) return;
      const { run } = useCapture.getState();
      const obstacle = relayObstacle(run);
      if (obstacle || !run || run.sessionId === null) {
        set({ ...withdraw(), error: { code: obstacle ?? "NO_CAPTURE" } });
        return;
      }
      const { sender, source, destination, destinationPort } = get().draft;
      const port = destinationPort.trim();
      if (!/^\d{1,5}$/.test(port)) {
        set({ ...withdraw(), error: { code: "INVALID_PORT" } });
        return;
      }
      set({ ...withdraw(), busy: "PLANNING" });
      const id = request;
      try {
        const plan = await planRelay(run.sessionId, {
          sender: sender.trim(),
          source: source.trim(),
          destination: destination.trim(),
          destinationPort: Number(port),
        });
        if (id !== request) return;
        const expiresAt = Date.now() + plan.expiresInSeconds * 1000;
        set({ pending: { plan, expiresAt }, busy: null });
      } catch (error) {
        if (id === request) set({ error: error as RelayCommandError, busy: null });
      }
    },

    async start() {
      const { pending } = get();
      const sessionId = useCapture.getState().run?.sessionId;
      if (!pending || sessionId == null) return;
      set({ ...withdraw(), busy: "STARTING" });
      try {
        show(sessionId, await startRelay(pending.plan.token));
      } catch (error) {
        set({ error: error as RelayCommandError });
      }
      set({ busy: null });
    },

    async stop() {
      const sessionId = useCapture.getState().run?.sessionId;
      if (get().busy || sessionId == null) return;
      set({ ...withdraw(), busy: "STOPPING" });
      try {
        const relay = await stopRelay(sessionId);
        if (relay) show(sessionId, relay);
      } catch (error) {
        set({ error: error as RelayCommandError });
      }
      set({ busy: null });
    },

    discard() {
      set(withdraw());
    },
  };
});

// A plan belongs to one run of a capture.
useCapture.subscribe(({ run }, before) => {
  const changed = run?.sessionId !== before.run?.sessionId || run?.phase !== before.run?.phase;
  if (changed && run?.phase !== "RUNNING") useRelay.getState().discard();
});
