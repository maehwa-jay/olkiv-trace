import { useEffect, useState } from "react";
import { useCapture } from "./capture";
import type { Run, View } from "./capture";
import type { D1Frame, Reception, RelayStatus, Signal, StreamSnapshot } from "./contracts";
import { streamId } from "./packets";

/** `trace_core::metrics::POSE_LIFETIME` */
export const POSE_LIFETIME_MS = 1500;
const TICK_MS = 100;

/**
 * `OFF`: no capture is listening. `HELD`: it is held for an adapter change. `NO_UPDATES`:
 * the capture has stopped reporting, so nothing is known about the present.
 */
export type LiveState = "OFF" | "HELD" | "NO_UPDATES" | Signal;

export interface Live {
  state: LiveState;
  /** The focused stream, also while it is silent. */
  stream: StreamSnapshot | null;
  /** The present position of that stream, never an old one. */
  pose: D1Frame | null;
}

/**
 * What can be shown as live. Rust withholds a position that is too old. The time since the
 * latest batch comes on top, so that a position also goes when no batch follows.
 */
export function liveState(
  run: Run | null,
  latest: View["latest"],
  focusedStream: string | null,
  sinceBatchMs: number,
): Live {
  const streams = latest?.metrics.streams ?? [];
  const stream = streams.find(({ key }) => streamId(key) === focusedStream) ?? null;
  const hidden = (state: LiveState): Live => ({ state, stream, pose: null });
  if (run?.phase !== "RUNNING" && run?.phase !== "STARTING") return hidden("OFF");
  if (!latest) return hidden("WAITING");
  if (latest.stats.state === "PAUSED") return hidden("HELD");
  if (sinceBatchMs >= POSE_LIFETIME_MS) return hidden("NO_UPDATES");
  const current = stream && stream.lastSeenAgeMs + sinceBatchMs < POSE_LIFETIME_MS;
  const pose = current ? stream.pose : null;
  return { state: signalNow(latest.metrics.reception, sinceBatchMs), stream, pose };
}

/** The word goes at the same moment as the position, not only with the next batch. */
function signalNow({ signal, lastPacketAgeMs }: Reception, sinceBatchMs: number): Signal {
  if (signal === "WAITING" || lastPacketAgeMs === null) return signal;
  return lastPacketAgeMs + sinceBatchMs < POSE_LIFETIME_MS ? signal : "UDP_STOPPED";
}

/** Not held still by the display pause: a position that stands still would look live. */
export function useLive(): Live {
  const { run, live, focusedStream, batchAt } = useCapture();
  const [, tick] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => tick((count) => count + 1), TICK_MS);
    return () => window.clearInterval(timer);
  }, []);
  const since = batchAt === null ? 0 : performance.now() - batchAt;
  return liveState(run, live.latest, focusedStream, since);
}

/** Why a running relay hands nothing on, as far as this Mac can tell. */
export function relayFinding(relay: RelayStatus): "FILTERED" | "SEND_FAILS" | null {
  if (relay.state !== "RUNNING" || relay.sent > 0) return null;
  if (relay.sendErrors > 0) return "SEND_FAILS";
  return relay.filtered > 0 ? "FILTERED" : null;
}
