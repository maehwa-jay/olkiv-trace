import type { CaptureStatus, Run, View } from "./capture";
import type { CaptureCommandError } from "./api";
import type { CapturePoint, NextStep, SkippedFrames, SourceRequest } from "./contracts";

/** `GRANTED` only after macOS has opened the capture. */
export type Permission = "NOT_NEEDED" | "NOT_ASKED" | "GRANTED" | "REFUSED";

export function permission(
  provider: SourceRequest["provider"],
  status: CaptureStatus,
  run: Run | null,
  error: CaptureCommandError | null,
): Permission {
  if (status === "PERMISSION_DENIED") return "REFUSED";
  if (!run && error?.code === "BIND_FAILED" && error.reason === "PERMISSION_DENIED") {
    return "REFUSED";
  }
  if (provider === "DIRECT_UDP") return "NOT_NEEDED";
  return run && run.sessionId !== null ? "GRANTED" : "NOT_ASKED";
}

export const skipReasons = [
  "fragmented",
  "truncated",
  "malformed",
  "ipv6",
  "otherProtocol",
] as const satisfies readonly (keyof SkippedFrames)[];

/** A count, `null` for what macOS does not tell, or `undefined` before any capture. */
export type Counter = number | null | undefined;

export interface HealthCounters {
  received: Counter;
  kernelDrops: Counter;
  queueDrops: Counter;
  /** Once in the packet list, and removed to make room. */
  evicted: Counter;
  /** Measured, but never in the packet list. */
  omitted: Counter;
  /** `null` for a capture that never sees frames. */
  skipped: SkippedFrames | null | undefined;
}

/** From the live view, because a display pause does not stop the capture. */
export function healthCounters({ latest, history }: View): HealthCounters {
  return {
    received: latest?.stats.receivedPackets,
    kernelDrops: latest?.stats.kernelDrops,
    queueDrops: latest?.stats.queueDrops,
    evicted: latest ? history.evicted : undefined,
    omitted: latest?.omittedPackets,
    skipped: latest ? latest.stats.skippedFrames : undefined,
  };
}

/** What to do, in this order. Empty when nothing is wrong, or the error text says it all. */
export function healthSteps(
  status: CaptureStatus,
  source: { provider: SourceRequest["provider"]; filtered: boolean },
  point: CapturePoint | null,
  error: CaptureCommandError | null,
): NextStep[] {
  switch (status) {
    case "IDLE":
      return ["START_CAPTURE"];
    case "PERMISSION_DENIED":
      return ["GRANT_CAPTURE_ACCESS", "USE_DIRECT_UDP"];
    case "DISCONNECTED":
      return ["CONNECT_ADAPTER", "CHECK_CABLE", "START_CAPTURE"];
    case "FAILED": {
      const gone = error?.code === "INTERFACE_NOT_FOUND" || error?.code === "INTERFACE_DOWN";
      return gone ? ["CONNECT_ADAPTER", "CHECK_CABLE", "START_CAPTURE"] : [];
    }
    case "WAITING": {
      const steps: NextStep[] = ["KEEP_WAITING"];
      if (source.provider === "DIRECT_UDP") {
        return [...steps, "CHECK_SENDER_OUTPUT", "SEND_TO_THIS_MAC", "CHECK_FIREWALL"];
      }
      // Between two other hosts, an ordinary port stays silent by design.
      if (point === null || point === "SWITCH_PORT") steps.push("USE_MIRROR_OR_TAP");
      steps.push("CHECK_SENDER_OUTPUT");
      if (source.filtered) steps.push("CHECK_PORT_FILTER");
      return steps;
    }
    default:
      return [];
  }
}
