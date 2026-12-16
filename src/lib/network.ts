import { create } from "zustand";
import { adapterId } from "./adapters";
import { cancelScan, offerScan, scanReport, startScan } from "./api";
import type { ScanCommandError } from "./api";
import { useCapture } from "./capture";
import type { Adapter, ScanOffer, ScanReport } from "./contracts";

const POLL_MS = 250;

/** One address, or a range in CIDR form. */
export type ScanKind = "PING" | "SCAN";

export interface PendingOffer {
  offer: ScanOffer;
  kind: ScanKind;
  /** On the clock of `Date.now()`. Rust decides; this is only for the display. */
  expiresAt: number;
}

export const networkTabs = [
  "discovery",
  "reach",
  "routes",
  "snapshots",
  "change",
  "secondary",
  "relay",
  "profiles",
] as const;
export type NetworkTab = (typeof networkTabs)[number];

interface NetworkStore {
  tab: NetworkTab;
  /** ID of the adapter that is inspected and probed. */
  selected: string | null;
  target: string;
  range: string;
  /** Waits for the approval of the user. */
  pending: PendingOffer | null;
  busy: "CHECKING" | "STARTING" | "CANCELLING" | null;
  report: ScanReport | null;
  error: ScanCommandError | null;

  openTab(tab: NetworkTab): void;
  select(id: string): void;
  edit(change: Partial<Pick<NetworkStore, "target" | "range">>): void;
  /** Asks which addresses would be probed. Sends nothing. */
  check(kind: ScanKind): Promise<void>;
  /** The only function that starts probes. */
  approve(): Promise<void>;
  discard(): void;
  cancel(): Promise<void>;
}

export const initialNetwork = {
  tab: "discovery",
  selected: null,
  target: "",
  range: "",
  pending: null,
  busy: null,
  report: null,
  error: null,
} satisfies Partial<NetworkStore>;

export const findById = (adapters: Adapter[] | undefined, id: string | null): Adapter | null =>
  adapters?.find((adapter) => id !== null && adapterId(adapter) === id) ?? null;

export const isScanning = ({ report }: Pick<NetworkStore, "report">): boolean =>
  report?.state === "RUNNING";

export const useNetwork = create<NetworkStore>()((set, get) => {
  /** An offer counts only for the latest request, and only while nothing was edited. */
  let request = 0;

  const withdraw = () => {
    request += 1;
    const { busy } = get();
    return { pending: null, error: null, busy: busy === "CHECKING" ? null : busy };
  };

  const follow = async (scanId: number) => {
    for (;;) {
      await new Promise((resolve) => setTimeout(resolve, POLL_MS));
      if (!isScanning(get()) || get().report?.scanId !== scanId) return;
      try {
        const report = await scanReport();
        // A cancel may have finished in the meantime.
        if (report && isScanning(get()) && report.scanId === scanId) set({ report });
      } catch (error) {
        // The scan may still be running, so keep asking.
        set({ error: error as ScanCommandError });
      }
    }
  };

  return {
    ...initialNetwork,

    openTab(tab) {
      set({ tab });
    },

    select(selected) {
      if (selected !== get().selected) set({ ...withdraw(), selected });
    },

    edit(change) {
      set({ ...withdraw(), ...change });
    },

    async check(kind) {
      if (get().busy || isScanning(get())) return;
      set(withdraw());
      const id = request;
      const { selected, target, range } = get();
      const adapter = findById(useCapture.getState().nics?.adapters, selected);
      if (!adapter?.present || !adapter.bsdName) {
        set({ error: { code: "ADAPTER_NOT_FOUND" } });
        return;
      }
      const text = (kind === "PING" ? target : range).trim();
      if (text === "" || (kind === "PING" && text.includes("/"))) {
        set({ error: { code: "INVALID_TARGETS", reason: { code: "INVALID_RANGE" } } });
        return;
      }
      set({ busy: "CHECKING" });
      try {
        const offer = await offerScan({ interface: adapter.bsdName, range: text });
        if (id !== request) return;
        const expiresAt = Date.now() + offer.expiresInSeconds * 1000;
        set({ pending: { offer, kind, expiresAt }, busy: null });
      } catch (error) {
        if (id === request) set({ error: error as ScanCommandError, busy: null });
      }
    },

    async approve() {
      const { pending, busy } = get();
      if (!pending || busy) return;
      const { offer } = pending;
      set({ pending: null, busy: "STARTING", error: null });
      try {
        const scanId = await startScan(offer.token);
        set({
          busy: null,
          report: {
            scanId,
            interface: offer.interface,
            state: "RUNNING",
            targetCount: offer.addresses.length,
            results: [],
          },
        });
        void follow(scanId);
      } catch (error) {
        set({ error: error as ScanCommandError, busy: null });
      }
    },

    discard() {
      set(withdraw());
    },

    async cancel() {
      if (!isScanning(get()) || get().busy) return;
      set({ busy: "CANCELLING", error: null });
      try {
        const report = await cancelScan();
        set(report ? { report, busy: null } : { busy: null });
      } catch (error) {
        set({ error: error as ScanCommandError, busy: null });
      }
    },
  };
});
