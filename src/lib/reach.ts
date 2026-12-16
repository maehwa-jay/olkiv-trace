import { create } from "zustand";
import { cancelScan, offerPing, offerTcpCheck, pingReport, startScan, tcpReport } from "./api";
import type { ScanCommandError } from "./api";
import { useCapture } from "./capture";
import type { PingOffer, PingReport, PingSample, TcpOffer, TcpReport } from "./contracts";
import { findById, useNetwork } from "./network";

const POLL_MS = 500;

export type ReachKind = "PING" | "TCP";
export type ReachError = ScanCommandError | { code: "PORT_NOT_A_NUMBER"; text: string };

export type PendingReach = (
  | { kind: "PING"; offer: PingOffer }
  | { kind: "TCP"; offer: TcpOffer }
) & {
  /** On the clock of `Date.now()`. Rust decides; this is only for the display. */
  expiresAt: number;
};

/** Continuous ping and TCP port check of `useNetwork.target` through its adapter. */
interface ReachStore {
  ports: string;
  /** Waits for the approval of the user. */
  pending: PendingReach | null;
  busy: "CHECKING" | "STARTING" | "CANCELLING" | null;
  /** The kind that was started last. It is shown first. */
  latest: ReachKind | null;
  ping: PingReport | null;
  tcp: TcpReport | null;
  error: ReachError | null;

  editPorts(ports: string): void;
  /** Asks what would be probed. Sends nothing. */
  check(kind: ReachKind): Promise<void>;
  /** The only function that starts a ping or a port check. */
  approve(): Promise<void>;
  discard(): void;
  cancel(): Promise<void>;
}

export const initialReach = {
  ports: "",
  pending: null,
  busy: null,
  latest: null,
  ping: null,
  tcp: null,
  error: null,
} satisfies Partial<ReachStore>;

/** What runs now, if anything. */
export const runningReach = ({ ping, tcp }: Pick<ReachStore, "ping" | "tcp">): ReachKind | null =>
  ping?.state === "RUNNING" ? "PING" : tcp?.state === "RUNNING" ? "TCP" : null;

/** The ports as numbers, or the first word that is none. Rust checks their values. */
export function parsePorts(text: string): number[] | { text: string } {
  const words = text.split(/[\s,;]+/).filter((word) => word !== "");
  // Longer numbers would not be whole any more.
  const wrong = words.find((word) => !/^\d{1,9}$/.test(word));
  return wrong === undefined ? words.map(Number) : { text: wrong };
}

/** Requests that ended without a reply, by reason. An interrupted one is in neither. */
export function pingCounts(samples: PingSample[]): { noReply: number; notSent: number } {
  const count = (status: PingSample["status"]) =>
    samples.filter((sample) => sample.status === status).length;
  return { noReply: count("NO_REPLY"), notSent: count("SEND_FAILED") };
}

export const useReach = create<ReachStore>()((set, get) => {
  /** An offer counts only for the latest request, and only while nothing was edited. */
  let request = 0;

  const withdraw = () => {
    request += 1;
    const { busy } = get();
    return { pending: null, error: null, busy: busy === "CHECKING" ? null : busy };
  };

  const read = async (kind: ReachKind, scanId: number) => {
    if (kind === "PING") {
      const ping = await pingReport();
      if (ping?.scanId === scanId && get().ping?.scanId === scanId) set({ ping });
    } else {
      const tcp = await tcpReport();
      if (tcp?.scanId === scanId && get().tcp?.scanId === scanId) set({ tcp });
    }
  };

  const isRunning = (kind: ReachKind, scanId: number) => {
    const report = kind === "PING" ? get().ping : get().tcp;
    return report?.scanId === scanId && report.state === "RUNNING";
  };

  const follow = async (kind: ReachKind, scanId: number) => {
    for (;;) {
      await new Promise((resolve) => setTimeout(resolve, POLL_MS));
      if (!isRunning(kind, scanId)) return;
      // A cancel reads the last report itself. When it fails, this goes on.
      if (get().busy === "CANCELLING") continue;
      try {
        await read(kind, scanId);
      } catch (error) {
        // It may still be running, so keep asking.
        set({ error: error as ScanCommandError });
      }
    }
  };

  return {
    ...initialReach,

    editPorts(ports) {
      set({ ...withdraw(), ports });
    },

    async check(kind) {
      if (get().busy || runningReach(get())) return;
      set(withdraw());
      const id = request;
      const { selected, target } = useNetwork.getState();
      const adapter = findById(useCapture.getState().nics?.adapters, selected);
      if (!adapter?.present || !adapter.bsdName) {
        set({ error: { code: "ADAPTER_NOT_FOUND" } });
        return;
      }
      const ports = kind === "TCP" ? parsePorts(get().ports) : [];
      if (!Array.isArray(ports)) {
        set({ error: { code: "PORT_NOT_A_NUMBER", ...ports } });
        return;
      }
      set({ busy: "CHECKING" });
      // Rust keeps one offer of any kind, so one of the device search ends here.
      useNetwork.getState().discard();
      const wanted = { interface: adapter.bsdName, address: target.trim() };
      try {
        const offered =
          kind === "PING"
            ? { kind, offer: await offerPing(wanted) }
            : { kind, offer: await offerTcpCheck({ ...wanted, ports }) };
        if (id !== request) return;
        const expiresAt = Date.now() + offered.offer.expiresInSeconds * 1000;
        set({ pending: { ...offered, expiresAt }, busy: null });
      } catch (error) {
        if (id === request) set({ error: error as ScanCommandError, busy: null });
      }
    },

    async approve() {
      const { pending } = get();
      if (!pending) return;
      set({ pending: null, busy: "STARTING", error: null });
      try {
        const scanId = await startScan(pending.offer.token);
        const { interface: name, address } = pending.offer;
        const begun = { state: "RUNNING", scanId, interface: name, address } as const;
        set({
          busy: null,
          latest: pending.kind,
          ...(pending.kind === "PING"
            ? { ping: { ...begun, sent: 0, replied: 0, rtt: null, samples: [] } }
            : { tcp: { ...begun, ports: pending.offer.ports, results: [] } }),
        });
        void follow(pending.kind, scanId);
      } catch (error) {
        set({ error: error as ScanCommandError, busy: null });
      }
    },

    discard() {
      set(withdraw());
    },

    async cancel() {
      const kind = runningReach(get());
      if (!kind || get().busy) return;
      const { scanId } = kind === "PING" ? get().ping! : get().tcp!;
      set({ busy: "CANCELLING", error: null });
      try {
        await cancelScan();
        await read(kind, scanId);
      } catch (error) {
        set({ error: error as ScanCommandError });
      }
      set({ busy: null });
    },
  };
});

// An approval is for the device and the adapter that were shown with it.
useNetwork.subscribe((now, before) => {
  const changed = now.selected !== before.selected || now.target !== before.target;
  const replaced = now.busy === "CHECKING" && before.busy !== "CHECKING";
  if (changed || replaced) useReach.getState().discard();
});
