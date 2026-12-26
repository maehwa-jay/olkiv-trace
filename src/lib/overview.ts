import type { CaptureStatus, Run } from "./capture";
import type { GeneratorStatus, RelayStatus } from "./contracts";

export type ActivityName = "CAPTURE" | "RELAY" | "SIGNAL" | "CHANGE" | "SECONDARY";

export interface ActivityInput {
  run: Run | null;
  status: CaptureStatus;
  relay: RelayStatus | null;
  signal: GeneratorStatus | null;
  /** `busy` of the IP change and of the secondary IP. Only applying changes macOS. */
  changing: string | null;
  secondary: string | null;
}

/** What runs now, in the order of the overview. A capture carries its status. */
export function runningActivities({
  run,
  status,
  relay,
  signal,
  changing,
  secondary,
}: ActivityInput): { name: ActivityName; status?: CaptureStatus }[] {
  const list: { name: ActivityName; status?: CaptureStatus }[] = [];
  if (run && run.phase !== "ENDED") list.push({ name: "CAPTURE", status });
  if (relay?.state === "RUNNING") list.push({ name: "RELAY" });
  if (signal?.state === "RUNNING") list.push({ name: "SIGNAL" });
  if (changing === "APPLYING") list.push({ name: "CHANGE" });
  if (secondary === "APPLYING") list.push({ name: "SECONDARY" });
  return list;
}
