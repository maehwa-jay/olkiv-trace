import { create } from "zustand";
import { generatorStatus, planGenerator, startGenerator, stopGenerator } from "./api";
import type { GeneratorCommandError } from "./api";
import { useCapture } from "./capture";
import type { Run, View } from "./capture";
import type {
  D1Field,
  GeneratorPlan,
  GeneratorRequest,
  GeneratorStatus,
  NicInventory,
  SignalAxis,
  SignalPattern,
} from "./contracts";

const POLL_MS = 500;
/** Of the runs of this page. An older one cannot have a packet in the table any more. */
const MAX_RUNS = 50;
/** The time between the send and the note of a received packet. */
const LATE_MICROS = 1_000_000;

export const LOOPBACK = "127.0.0.1";
export const signalAxes = ["PAN", "TILT", "ROLL", "X", "Y", "Z"] as const;
export const signalFields = [
  "CAMERA_ID",
  ...signalAxes,
  "ZOOM",
  "FOCUS",
] as const satisfies D1Field[];
export const patternKinds = ["FIXED", "AXIS", "ZOOM_FOCUS"] as const;

export type NumberField = D1Field | "PORT" | "TRAVEL" | "PERIOD" | "RATE" | "SECONDS";

/** As typed. Addresses and the port are never filled in on their own. */
export interface GeneratorDraft {
  /** Address of this Mac to send from. */
  source: string;
  destination: string;
  numbers: Record<NumberField, string>;
  pattern: SignalPattern["kind"];
  axis: SignalAxis;
}

export type GeneratorUiError = GeneratorCommandError | { code: "NOT_A_NUMBER"; field: NumberField };

export interface PendingSignal {
  plan: GeneratorPlan;
  /** On the clock of `Date.now()`. Rust decides; this is only for the display. */
  expiresAt: number;
}

/** When this Mac sent a test signal, and from where. */
export interface SignalRun {
  /** `address:port` */
  source: string;
  fromMicros: number;
  /** `null` while it runs. */
  toMicros: number | null;
}

interface GeneratorStore {
  draft: GeneratorDraft;
  /** Waits for the confirmation of the user. */
  pending: PendingSignal | null;
  /** The user has stated that the network is no control or broadcast network. */
  confirmed: boolean;
  busy: "PLANNING" | "STARTING" | "STOPPING" | null;
  /** The running or the last signal. */
  status: GeneratorStatus | null;
  runs: readonly SignalRun[];
  error: GeneratorUiError | null;

  edit(change: Partial<Omit<GeneratorDraft, "numbers">>): void;
  editNumber(field: NumberField, text: string): void;
  confirm(confirmed: boolean): void;
  /** Checks the settings. Sends nothing. */
  plan(): Promise<void>;
  /** The only function that starts a signal. */
  start(): Promise<void>;
  stop(): Promise<void>;
  discard(): void;
}

export const initialGenerator = {
  draft: {
    source: "",
    destination: "",
    numbers: {
      PORT: "",
      CAMERA_ID: "1",
      PAN: "0",
      TILT: "0",
      ROLL: "0",
      X: "0",
      Y: "0",
      Z: "0",
      ZOOM: "0",
      FOCUS: "0",
      TRAVEL: "10",
      PERIOD: "4",
      RATE: "60",
      SECONDS: "60",
    },
    pattern: "FIXED",
    axis: "PAN",
  },
  pending: null,
  confirmed: false,
  busy: null,
  status: null,
  runs: [],
  error: null,
} satisfies Partial<GeneratorStore>;

/** Returns an error for what is no number. Every limit is checked by Rust. */
export function toSignalRequest(draft: GeneratorDraft): GeneratorRequest | GeneratorUiError {
  const { source, destination, numbers, pattern: kind, axis } = draft;
  let wrong: NumberField | null = null;
  const read = (field: NumberField, whole: boolean): number => {
    const text = numbers[field].trim();
    // A longer number would not be exact any more.
    const valid = (whole ? /^[+-]?\d{1,9}$/ : /^[+-]?\d{1,9}(\.\d{1,9})?$/).test(text);
    if (!valid) wrong ??= field;
    return Number(text);
  };
  const destinationPort = read("PORT", true);
  const values = {
    cameraId: read("CAMERA_ID", true),
    panDeg: read("PAN", false),
    tiltDeg: read("TILT", false),
    rollDeg: read("ROLL", false),
    xMm: read("X", false),
    yMm: read("Y", false),
    zMm: read("Z", false),
    zoomRaw: read("ZOOM", true),
    focusRaw: read("FOCUS", true),
  };
  const pattern: SignalPattern =
    kind === "FIXED"
      ? { kind }
      : kind === "AXIS"
        ? { kind, axis, travel: read("TRAVEL", false), periodSeconds: read("PERIOD", false) }
        : { kind, travel: read("TRAVEL", true), periodSeconds: read("PERIOD", false) };
  const rate = read("RATE", false);
  const seconds = read("SECONDS", true);
  if (wrong) return { code: "NOT_A_NUMBER", field: wrong };
  return {
    source: source.trim(),
    destination: destination.trim(),
    destinationPort,
    signal: { ...values, pattern, rate, seconds },
  };
}

/** The addresses of this Mac that can reach another device. Rust checks them again. */
export const sendingAddresses = (nics: NicInventory | null) =>
  (nics?.adapters ?? [])
    .filter(({ present, kind }) => present && (kind === "ETHERNET" || kind === "WIFI"))
    .flatMap((adapter) => adapter.ipv4.map(({ address }) => ({ adapter, address })));

/** Whether this Mac has sent the packet as a test signal. Nothing in D1 itself tells that. */
export const isTestSignal = (runs: readonly SignalRun[], src: string, unixMicros: number) =>
  runs.some(
    ({ source, fromMicros, toMicros }) =>
      source === src &&
      unixMicros >= fromMicros &&
      (toMicros === null || unixMicros <= toMicros + LATE_MICROS),
  );

export const isTestStream = (runs: readonly SignalRun[], src: string) =>
  runs.some(({ source }) => source === src);

/** The senders in the running capture that use this camera ID already. */
export function camerasInUse(
  run: Run | null,
  latest: View["latest"],
  runs: readonly SignalRun[],
  cameraId: number,
): string[] {
  if (!run || run.phase === "ENDED") return [];
  const keys = latest?.metrics.streams.map(({ key }) => key) ?? [];
  const others = keys.filter((key) => key.cameraId === cameraId && !isTestStream(runs, key.src));
  return [...new Set(others.map(({ src }) => src))];
}

export const useGenerator = create<GeneratorStore>()((set, get) => {
  /** A plan counts only for the latest request, and only while nothing was edited. */
  let request = 0;

  const withdraw = () => {
    request += 1;
    const { busy } = get();
    const rest = { pending: null, confirmed: false, error: null };
    return { ...rest, busy: busy === "PLANNING" ? null : busy };
  };

  /** The run of a signal is found by its start, which no other has. */
  const show = (status: GeneratorStatus) => {
    const fromMicros = status.startedUnixMicros;
    const source = `${status.path.source}:${status.sourcePort}`;
    const run: SignalRun = { source, fromMicros, toMicros: status.endedUnixMicros };
    const others = get().runs.filter((known) => known.fromMicros !== fromMicros);
    set({ status, runs: [...others, run].slice(-MAX_RUNS) });
  };

  const follow = async (started: number) => {
    const current = () => {
      const { status } = get();
      return status?.state === "RUNNING" && status.startedUnixMicros === started;
    };
    for (;;) {
      await new Promise((resolve) => setTimeout(resolve, POLL_MS));
      if (!current()) return;
      try {
        const status = await generatorStatus();
        // A stop may have been answered in the meantime.
        if (status && current() && status.startedUnixMicros === started) show(status);
      } catch (error) {
        // It may still be sending, so keep asking.
        set({ error: error as GeneratorCommandError });
      }
    }
  };

  return {
    ...initialGenerator,

    edit(change) {
      set({ ...withdraw(), draft: { ...get().draft, ...change } });
    },

    editNumber(field, text) {
      const { draft } = get();
      set({ ...withdraw(), draft: { ...draft, numbers: { ...draft.numbers, [field]: text } } });
    },

    confirm(confirmed) {
      set({ confirmed });
    },

    async plan() {
      if (get().busy || get().status?.state === "RUNNING") return;
      const wanted = toSignalRequest(get().draft);
      if ("code" in wanted) {
        set({ ...withdraw(), error: wanted });
        return;
      }
      set({ ...withdraw(), busy: "PLANNING" });
      const id = request;
      try {
        const plan = await planGenerator(wanted);
        if (id !== request) return;
        const expiresAt = Date.now() + plan.expiresInSeconds * 1000;
        set({ pending: { plan, expiresAt }, busy: null });
      } catch (error) {
        if (id === request) set({ error: error as GeneratorCommandError, busy: null });
      }
    },

    async start() {
      const { pending, confirmed, busy } = get();
      if (!pending || !confirmed || busy) return;
      set({ ...withdraw(), busy: "STARTING" });
      try {
        const status = await startGenerator(pending.plan.token);
        show(status);
        void follow(status.startedUnixMicros);
      } catch (error) {
        set({ error: error as GeneratorCommandError });
      }
      set({ busy: null });
    },

    async stop() {
      if (get().busy || get().status?.state !== "RUNNING") return;
      set({ busy: "STOPPING", error: null });
      try {
        const status = await stopGenerator();
        if (status) show(status);
      } catch (error) {
        set({ error: error as GeneratorCommandError });
      }
      set({ busy: null });
    },

    discard() {
      set(withdraw());
    },
  };
});

/** The signal that is being sent now, or `null`. */
export const useRunningSignal = (): GeneratorStatus | null =>
  useGenerator(({ status }) => (status?.state === "RUNNING" ? status : null));

/** Why no signal can start now. Rust checks it again. */
export const useRelayBlocks = (): boolean =>
  useCapture(({ live }) => live.latest?.relay?.state === "RUNNING");
