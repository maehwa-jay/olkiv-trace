import { useCapture } from "./capture";
import type { View } from "./capture";
import { useChange } from "./change";
import type { ObservedPacket } from "./contracts";
import { useDiagnostics } from "./diagnostics";
import { useEvents } from "./events";
import { useGenerator } from "./generator";
import { useLocale } from "./i18n";
import { useNetwork } from "./network";
import { useProfileFiles } from "./profileFiles";
import { useProfiles } from "./profiles";
import { useReach } from "./reach";
import { useRecordings } from "./recordings";
import { useRelay } from "./relay";
import { useRoutes } from "./routes";
import { useSecondary } from "./secondary";
import { useSnapshots } from "./snapshots";
import { useUpdates } from "./update";

/** Every store of the UI. `uiLog.test.ts` fails when one is missing here. */
export const stores = {
  useCapture,
  useChange,
  useDiagnostics,
  useEvents,
  useGenerator,
  useLocale,
  useNetwork,
  useProfileFiles,
  useProfiles,
  useReach,
  useRecordings,
  useRelay,
  useRoutes,
  useSecondary,
  useSnapshots,
  useUpdates,
};

/** What every store holds, for the checks that look for values of the other mode. */
export const storeContents = () =>
  JSON.parse(
    JSON.stringify(
      Object.fromEntries(Object.entries(stores).map(([name, store]) => [name, store.getState()])),
    ),
  ) as Record<keyof typeof stores, Record<string, unknown>>;

/** Characters of JSON kept in one page, so that a long run cannot fill the memory. */
export const MAX_LOG_CHARACTERS = 8 * 1024 * 1024;

/** One change of the capture state in the UI. */
export interface UiLogEntry {
  latest: View["latest"];
  /** The packets this change added to the list. */
  packets: ObservedPacket[];
}

/**
 * Appends what the store holds after each batch to `log` as JSON. Once the limit is
 * reached, one entry `{"full":true}` follows and nothing more. Returns a function that
 * ends the log.
 */
export function startUiLog(log: string[], limit = MAX_LOG_CHARACTERS): () => void {
  let room = limit;
  const end = useCapture.subscribe(({ live }, { live: before }) => {
    if (live === before || !live.latest) return;
    const shown = before.history.packets.at(-1)?.seq ?? 0;
    const entry: UiLogEntry = {
      latest: live.latest,
      packets: live.history.packets.filter(({ seq }) => seq > shown),
    };
    const line = JSON.stringify(entry);
    room -= line.length;
    if (room < 0) {
      log.push('{"full":true}');
      end();
      return;
    }
    log.push(line);
  });
  return end;
}
