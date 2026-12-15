import { Channel, invoke } from "@tauri-apps/api/core";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type {
  AppInfo,
  CaptureBatch,
  CaptureRequest,
  InventoryError,
  NicInventory,
  ProfileInput,
  ProfileList,
  ScanError,
  ScanOffer,
  ScanReport,
  ScanRequest,
  SessionError,
  SessionStats,
  StoreError,
} from "./contracts";

/** The call itself failed, for example because an argument has the wrong type. */
export interface IpcError {
  code: "IPC_FAILED";
  detail: string;
}

/**
 * Every promise below rejects with `IpcError` or with the error type named at the
 * function, so a handler can always switch on `code`.
 */
async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    if (typeof error === "object" && error !== null && "code" in error) throw error;
    throw { code: "IPC_FAILED", detail: String(error) } satisfies IpcError;
  }
}

export const appInfo = () => call<AppInfo>("app_info");

export type ListNicsError = InventoryError | IpcError;
/** Rejects with `ListNicsError`. */
export const listNics = () => call<NicInventory>("list_nics");

export type ProfileCommandError = StoreError | IpcError;
/** This and the other profile functions reject with `ProfileCommandError`. */
export const listProfiles = () => call<ProfileList>("list_profiles");
/** Resolves with the ID of the new profile. */
export const createProfile = (input: ProfileInput) => call<number>("create_profile", { input });
export const updateProfile = (id: number, input: ProfileInput) =>
  call<null>("update_profile", { id, input });
export const deleteProfile = (id: number) => call<null>("delete_profile", { id });
/** Resolves with a JSON document for `importProfiles`. */
export const exportProfiles = (ids: number[]) => call<string>("export_profiles", { ids });
/** Resolves with the IDs of the added profiles. */
export const importProfiles = (document: string) =>
  call<number[]>("import_profiles", { document });

export type CaptureCommandError = SessionError | IpcError;

/**
 * Resolves with the session ID and rejects with `CaptureCommandError`. `onBatch` runs
 * about ten times a second, possibly before the ID is known. A session whose last batch
 * reports a failure still has to be stopped.
 */
export function startCapture(
  request: CaptureRequest,
  onBatch: (batch: CaptureBatch) => void,
): Promise<number> {
  const channel = new Channel<CaptureBatch>((batch) => {
    try {
      onBatch(batch);
    } finally {
      // Without this the native side stops sending after a few batches.
      if (!batch.last) {
        call("ack_batch", { sessionId: batch.stats.sessionId, batch: batch.batch }).catch(
          (error: unknown) => console.error("ack_batch failed", error),
        );
      }
    }
  });
  return call<number>("start_capture", { request, onBatch: channel });
}

/** Resolves once the port or interface is free. Rejects with `CaptureCommandError`. */
export const stopCapture = (sessionId: number) =>
  call<SessionStats>("stop_capture", { sessionId });

export type ScanCommandError = ScanError | IpcError;
/**
 * Lists the addresses of a ping or scan for approval and sends nothing. This and the
 * other scan functions reject with `ScanCommandError`.
 */
export const offerScan = (request: ScanRequest) => call<ScanOffer>("offer_scan", { request });
/** Sends probes. Call this only after the user has approved the offer with this token. */
export const startScan = (token: string) => call<number>("start_scan", { token });
/** The running or the last scan. */
export const scanReport = () => call<ScanReport | null>("scan_report");
/** Resolves after the last probe. */
export const cancelScan = () => call<ScanReport | null>("cancel_scan");
