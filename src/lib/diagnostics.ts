import { create } from "zustand";
import { adapterTitle } from "./adapters";
import { diagnose, readDiagnosis, saveDiagnosis } from "./api";
import type { IpcError, RecordingCommandError } from "./api";
import { findAdapter, useCapture } from "./capture";
import type { Draft } from "./capture";
import type {
  AdapterFacts,
  CaptureFacts,
  CapturePoint,
  Diagnosis,
  Observations,
  OperatorAnswer,
  ProbeResult,
  SavedDiagnosis,
  Stage,
} from "./contracts";
import { eventLog } from "./events";
import { findById, useNetwork } from "./network";
import { packetKind } from "./packets";
import { recordingName } from "./recordings";

type CaptureState = ReturnType<typeof useCapture.getState>;
type NetworkState = ReturnType<typeof useNetwork.getState>;

/** What the capture listens to, or would listen to. */
const source = ({ run, draft }: Pick<CaptureState, "run" | "draft">) =>
  run?.request.source ?? draft;

const sourceId = (provider: Draft["provider"], name: string | null) => `${provider} ${name ?? ""}`;

/** The name of the adapter, and what is known about it. */
function adapterFacts(capture: CaptureState, selected: string | null): AdapterFacts | null {
  const { nics, nicsError } = capture;
  const chosen = source(capture).interface;
  const adapter = chosen ? findAdapter(nics, chosen) : findById(nics?.adapters, selected);
  if (!chosen && selected === null) return null;
  // A hardware identity is all that is left of a selected adapter that macOS forgot.
  const name =
    chosen || (adapter && (adapter.bsdName ?? adapterTitle(adapter))) || selected!.split("/").at(-1)!;
  if (!nics || nicsError) return { state: "UNREADABLE", name };
  if (!adapter?.present) return { state: "ABSENT", name };
  const { link, speedBps, ipv4 } = adapter;
  return { state: "PRESENT", name, link, speedBps, ipv4 };
}

function probeFacts(result: ProbeResult | undefined, now: number): Observations["probe"] {
  if (!result) return null;
  const { unixMicros } = result;
  const settled = { unixMicros, ageMs: Math.max(0, now - unixMicros / 1000) };
  if (result.status === "REPLIED") {
    return { outcome: { code: "REPLIED", rttMs: result.rttMs }, ...settled };
  }
  if (result.status === "ARP_ONLY") return { outcome: { code: "ARP_ONLY" }, ...settled };
  switch (result.reason.code) {
    case "NO_REPLY":
    case "SEND_FAILED":
      return { outcome: result.reason, ...settled };
    default:
      // The scan ended first, so nothing was found out.
      return null;
  }
}

/** From the live state, also while the display is paused. */
function captureFacts({ run, error, live, draft }: CaptureState): CaptureFacts | null {
  const nothing = {
    provider: draft.provider,
    listenedMs: 0,
    receivedPackets: 0,
    lastPacket: null,
    validPackets: 0,
    checksumErrors: 0,
    lastValidAgeMs: null,
    streamDestinations: [],
    relay: null,
  };
  if (!run) {
    if (!error) return null;
    const denied = error.code === "PERMISSION_DENIED";
    return { ...nothing, state: denied ? "PERMISSION_DENIED" : "FAILED" };
  }
  const { provider } = run.request.source;
  const { latest, history } = live;
  if (!latest) return { ...nothing, provider, state: run.phase === "ENDED" ? "ENDED" : "RUNNING" };

  const { stats, metrics, elapsedMs, gaps, relay } = latest;
  let state: CaptureFacts["state"] = run.phase === "ENDED" ? "ENDED" : "RUNNING";
  if (stats.state === "PAUSED") state = "HELD";
  if (stats.state === "FAILED") {
    state = stats.error.code === "PERMISSION_DENIED" ? "PERMISSION_DENIED" : "FAILED";
  }
  const { streams, unattributedChecksumErrors, untrackedPackets } = metrics;
  const total = (values: number[]) => values.reduce((sum, value) => sum + value, 0);
  const last = history.packets.at(-1);
  return {
    provider,
    state,
    listenedMs: elapsedMs - (gaps.at(-1)?.toMs ?? 0),
    receivedPackets: stats.receivedPackets,
    lastPacket: last
      ? { kind: packetKind(last), ageMs: Math.max(0, elapsedMs - last.atMs) }
      : null,
    validPackets: total(streams.map((stream) => stream.validPackets)) + untrackedPackets,
    checksumErrors:
      total(streams.map((stream) => stream.checksumErrors)) + unattributedChecksumErrors,
    lastValidAgeMs:
      streams.length > 0 ? Math.min(...streams.map((stream) => stream.lastSeenAgeMs)) : null,
    streamDestinations: streams
      .filter((stream) => stream.activity !== "STALE")
      .map((stream) => stream.key.dst.address),
    relay: relay && {
      destination: relay.path.destination,
      running: relay.state === "RUNNING",
      sent: relay.sent,
    },
  };
}

/** What the operator stated, each bound to the situation in which it was stated. */
export interface Statements {
  point: { value: CapturePoint; source: string } | null;
  application: (OperatorAnswer & { sessionId: number | null }) | null;
}

/** The statements that still apply. */
export function currentStatements(
  { point, application }: Statements,
  capture: Pick<CaptureState, "run" | "draft">,
): { point: CapturePoint | null; application: OperatorAnswer | null } {
  const { provider, interface: name } = source(capture);
  const sameCapture = application?.sessionId === (capture.run?.sessionId ?? null);
  return {
    point: point?.source === sourceId(provider, name) ? point.value : null,
    application:
      application && sameCapture
        ? { reacts: application.reacts, unixMillis: application.unixMillis }
        : null,
  };
}

/** Collects what TRACE knows, without judging it. The rules are in Rust. */
export function observe(
  capture: CaptureState,
  network: Pick<NetworkState, "selected" | "target" | "report">,
  statements: Statements,
  now: number,
): Observations {
  const adapter = adapterFacts(capture, network.selected);
  const target = network.target.trim() || null;
  const result =
    network.report?.interface === adapter?.name
      ? network.report?.results.find(({ address }) => address === target)
      : undefined;
  const { point, application } = currentStatements(statements, capture);
  return {
    adapter,
    target,
    probe: probeFacts(result, now),
    capture: captureFacts(capture),
    capturePoint: point,
    application,
  };
}

/** The panel under the stages: what the user stated, or the event log. */
export type BottomTab = "INFO" | "EVENTS";

interface DiagnosticsStore extends Statements {
  /** Kept here, so the overview can open the event log. */
  bottomTab: BottomTab;
  showTab(tab: BottomTab): void;
  /** `null` until the rules have answered, and after they could not. */
  diagnosis: Diagnosis | null;
  error: IpcError | null;
  /** `null` follows the stage where to continue. */
  selected: Stage | null;
  saving: boolean;
  /** The last file that was saved, or why none was. */
  saved: string | null;
  saveError: RecordingCommandError | null;
  /** A saved diagnosis shown in place of the present one. The present one goes on meanwhile. */
  viewing: SavedDiagnosis | null;
  opening: boolean;
  openError: RecordingCommandError | null;

  refresh(): Promise<void>;
  select(stage: Stage): void;
  statePoint(value: CapturePoint | null): Promise<void>;
  /** The only way to settle the application stage. `null` withdraws the answer. */
  answer(reacts: boolean | null): Promise<void>;
  /** Writes what is known now, and its diagnosis, to a new file. */
  save(): Promise<void>;
  /** Reads a saved diagnosis to show it. Resolves with whether that worked. */
  openSaved(file: string): Promise<boolean>;
  /** Back to the present diagnosis. */
  closeSaved(): void;
}

/** The diagnosis on screen: a saved one while it is open, or else the present one. */
export const shownDiagnosis = ({
  viewing,
  diagnosis,
}: Pick<DiagnosticsStore, "viewing" | "diagnosis">): Diagnosis | null =>
  viewing?.diagnosis ?? diagnosis;

export const initialDiagnostics = {
  diagnosis: null,
  error: null,
  selected: null,
  point: null,
  application: null,
  saving: false,
  saved: null,
  saveError: null,
  viewing: null,
  opening: false,
  openError: null,
  bottomTab: "INFO",
} satisfies Partial<DiagnosticsStore>;

export const useDiagnostics = create<DiagnosticsStore>()((set, get) => {
  /** Only the answer to the latest request counts. */
  let request = 0;
  const now = () => observe(useCapture.getState(), useNetwork.getState(), get(), Date.now());

  return {
    ...initialDiagnostics,

    async refresh() {
      const id = ++request;
      try {
        const diagnosis = await diagnose(now());
        if (id === request) set({ diagnosis, error: null });
      } catch (error) {
        // An old result would pass for the present state.
        if (id === request) set({ diagnosis: null, error: error as IpcError });
      }
    },

    showTab(bottomTab) {
      set({ bottomTab });
    },

    select(selected) {
      set({ selected });
    },

    async statePoint(value) {
      const { provider, interface: name } = source(useCapture.getState());
      set({ point: value && { value, source: sourceId(provider, name) } });
      await get().refresh();
    },

    async answer(reacts) {
      const sessionId = useCapture.getState().run?.sessionId ?? null;
      set({
        application: reacts === null ? null : { reacts, unixMillis: Date.now(), sessionId },
      });
      await get().refresh();
    },

    async openSaved(file) {
      if (get().opening) return false;
      set({ opening: true, openError: null });
      try {
        const viewing = await readDiagnosis(file);
        set({ viewing, opening: false, selected: null });
        return true;
      } catch (error) {
        set({ opening: false, openError: error as RecordingCommandError });
        return false;
      }
    },

    closeSaved() {
      set({ viewing: null, selected: null });
    },

    async save() {
      if (get().saving || get().viewing) return;
      set({ saving: true, saved: null, saveError: null });
      try {
        const name = recordingName("diagnosis", new Date());
        set({ saved: await saveDiagnosis(name, now(), eventLog()) });
      } catch (error) {
        set({ saveError: error as RecordingCommandError });
      }
      set({ saving: false });
    },
  };
});
