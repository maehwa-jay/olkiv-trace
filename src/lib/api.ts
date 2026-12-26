import { Channel, invoke } from "@tauri-apps/api/core";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type {
  AppInfo,
  CaptureBatch,
  CaptureRequest,
  ChangeCommandError,
  ChangePlan,
  ChangeReport,
  ChangeRequest,
  ChangeState,
  ComparisonReport,
  Diagnosis,
  EventLog,
  ExportFormat,
  Exported,
  GeneratorError,
  GeneratorPlan,
  GeneratorRequest,
  GeneratorStatus,
  ImportCandidate,
  InventoryError,
  Neighbor,
  NicInventory,
  Observations,
  PingOffer,
  PingReport,
  PingRequest,
  PortOwner,
  ProfileExport,
  ProfileInput,
  ProfileList,
  RecordingError,
  RecordingList,
  RecordingStatus,
  RelayError,
  RelayPlan,
  RelayRequest,
  RelayStatus,
  RouteAnswer,
  RouteEntry,
  RouteError,
  SavedDiagnosis,
  ScanError,
  ScanOffer,
  ScanReport,
  ScanRequest,
  SecondaryCommandError,
  SecondaryOverview,
  SecondaryPlan,
  SecondaryReport,
  SecondaryRequest,
  SessionError,
  SessionStats,
  SettingsInfo,
  SnapshotEntry,
  SnapshotError,
  SnapshotList,
  StoreError,
  TcpOffer,
  TcpReport,
  TcpRequest,
  UpdateCheck,
  UpdateError,
  UpdateProgress,
  UpdateSettings,
} from "./contracts";
import { demoInvoke, startDemoCapture } from "./demo";
import type { DemoError } from "./demo";
import { isDemo } from "./mode";

/**
 * The call itself failed, for example because an argument has the wrong type, or Demo mode
 * has no such function.
 */
export type IpcError = { code: "IPC_FAILED"; detail: string } | DemoError;

/**
 * Every promise below rejects with `IpcError` or with the error type named at the
 * function, so a handler can always switch on `code`.
 */
async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  try {
    const native = () => invoke<T>(command, args);
    return isDemo ? ((await demoInvoke(command, native)) as T) : await native();
  } catch (error) {
    if (typeof error === "object" && error !== null && "code" in error) throw error;
    throw { code: "IPC_FAILED", detail: String(error) } satisfies IpcError;
  }
}

export const appInfo = () => call<AppInfo>("app_info");

export type ListNicsError = InventoryError | IpcError;
/** Rejects with `ListNicsError`. */
export const listNics = () => call<NicInventory>("list_nics");

export type RouteCommandError = RouteError | IpcError;
/** Reads a table of the kernel. This and the next two send nothing and reject with `RouteCommandError`. */
export const readRoutes = () => call<RouteEntry[]>("read_routes");
export const readNeighbors = () => call<Neighbor[]>("read_neighbors");
/** Asks the kernel, not the network, which way a packet would take. */
export const lookupRoute = (target: string) => call<RouteAnswer>("lookup_route", { target });

export type ProfileCommandError = StoreError | IpcError;
/** This and the other profile functions reject with `ProfileCommandError`. */
export const listProfiles = () => call<ProfileList>("list_profiles");
/** Resolves with the ID of the new profile. */
export const createProfile = (input: ProfileInput) => call<number>("create_profile", { input });
export const updateProfile = (id: number, input: ProfileInput) =>
  call<null>("update_profile", { id, input });
export const deleteProfile = (id: number) => call<null>("delete_profile", { id });

export type ProfileExportCommandError = ProfileCommandError | RecordingError;
/**
 * Writes the profiles to a new file next to the recordings. Rejects with
 * `ProfileExportCommandError`.
 */
export const exportProfiles = (ids: number[], name: string) =>
  call<ProfileExport>("export_profiles", { ids, name });
/** Resolves with what `importProfiles` would add. Saves nothing. */
export const previewProfileImport = (document: string) =>
  call<ImportCandidate[]>("preview_profile_import", { document });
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
  if (isDemo) return Promise.resolve(startDemoCapture(request, onBatch));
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

/** The programs of this user that hold a UDP port. Rejects with `IpcError`. */
export const portOwners = (port: number) => call<PortOwner[]>("port_owners", { port });

export type RelayCommandError = RelayError | IpcError;
/**
 * Checks the path from a running capture to the destination and sends nothing. This and
 * the other relay functions reject with `RelayCommandError`.
 */
export const planRelay = (sessionId: number, request: RelayRequest) =>
  call<RelayPlan>("plan_relay", { sessionId, request });
/** Sends from now on. Call this only after the user has confirmed the plan with this token. */
export const startRelay = (token: string) => call<RelayStatus>("start_relay", { token });
/** Resolves after the last datagram. `null` when the session has no relay. */
export const stopRelay = (sessionId: number) =>
  call<RelayStatus | null>("stop_relay", { sessionId });

export type GeneratorCommandError = GeneratorError | IpcError;
/**
 * Checks the destination and the values of a test signal and sends nothing. This and the
 * other generator functions reject with `GeneratorCommandError`.
 */
export const planGenerator = (request: GeneratorRequest) =>
  call<GeneratorPlan>("plan_generator", { request });
/** Sends from now on. Call this only after the user has confirmed the plan with this token. */
export const startGenerator = (token: string) =>
  call<GeneratorStatus>("start_generator", { token });
/** Resolves after the last packet. */
export const stopGenerator = () => call<GeneratorStatus | null>("stop_generator");
/** The running or the last test signal of this page. */
export const generatorStatus = () => call<GeneratorStatus | null>("generator_status");

/** Records a running session into a new file. Rejects with `CaptureCommandError`. */
export const startRecording = (sessionId: number, name: string, maxBytes: number) =>
  call<RecordingStatus>("start_recording", { sessionId, name, maxBytes });
/** Resolves once the file is complete. Rejects with `CaptureCommandError`. */
export const stopRecording = (sessionId: number) =>
  call<RecordingStatus>("stop_recording", { sessionId });

export type RecordingCommandError = RecordingError | IpcError;
/** This and the functions below reject with `RecordingCommandError`. */
export const listRecordings = () => call<RecordingList>("list_recordings");
/** Writes a new file next to the recording. */
export const exportRecording = (file: string, format: ExportFormat) =>
  call<Exported>("export_recording", { file, format });
/** Selects the file in Finder. */
export const revealRecording = (file: string) => call<null>("reveal_recording", { file });

export type ScanCommandError = ScanError | IpcError;
/**
 * Lists the addresses of a ping or scan for approval and sends nothing. This and the
 * other scan functions reject with `ScanCommandError`.
 */
export const offerScan = (request: ScanRequest) => call<ScanOffer>("offer_scan", { request });
/** Sends probes. Call this only after the user has approved the offer with this token. */
export const offerPing = (request: PingRequest) => call<PingOffer>("offer_ping", { request });
export const offerTcpCheck = (request: TcpRequest) =>
  call<TcpOffer>("offer_tcp_check", { request });
export const startScan = (token: string) => call<number>("start_scan", { token });
/** The running or the last scan. */
export const scanReport = () => call<ScanReport | null>("scan_report");
/** Resolves after the last probe. */
export const pingReport = () => call<PingReport | null>("ping_report");
export const tcpReport = () => call<TcpReport | null>("tcp_report");
export const cancelScan = () => call<ScanReport | null>("cancel_scan");

export type AdapterChangeError = ChangeCommandError | IpcError;
/** Reads only. This and the functions below reject with `AdapterChangeError`. */
export const changeState = () => call<ChangeState>("change_state");
/** Checks the request and resolves with what would change. Writes nothing. */
export const planChange = (request: ChangeRequest) =>
  call<ChangePlan>("plan_change", { request });
/** The same for the way back from a change that did not end cleanly. */
export const planRecovery = () => call<ChangePlan>("plan_recovery");
/**
 * Changes the settings of this Mac. Call this only after the user has confirmed the plan
 * with this token. Resolves when the result is settled, which can take minutes.
 */
export const applyChange = (token: string, defaultRouteApproved: boolean) =>
  call<ChangeReport>("apply_change", { token, defaultRouteApproved });
/** Keeps the adapter as it is and forgets the recovery. */
export const dismissRecovery = () => call<null>("dismiss_recovery");

export type SecondaryAddressError = SecondaryCommandError | IpcError;
/** Reads only. This and the functions below reject with `SecondaryAddressError`. */
export const secondaryState = () => call<SecondaryOverview>("secondary_state");
/** Checks an additional address and resolves with what would change. Writes nothing. */
export const planSecondary = (request: SecondaryRequest) =>
  call<SecondaryPlan>("plan_secondary", { request });
/** The same for taking away the address that TRACE has on record. */
export const planSecondaryRemoval = () => call<SecondaryPlan>("plan_secondary_removal");
/**
 * Adds or removes the address. Call this only after the user has confirmed the plan with
 * this token. Resolves when the result is settled, which can take minutes.
 */
export const applySecondary = (token: string) =>
  call<SecondaryReport>("apply_secondary", { token });
/** Drops the record of an address that TRACE cannot remove. Changes nothing in macOS. */
export const forgetSecondary = () => call<null>("forget_secondary");

export type SnapshotCommandError = SnapshotError | IpcError;
/** This and the functions below reject with `SnapshotCommandError`. None changes a setting. */
export const listSnapshots = () => call<SnapshotList>("list_snapshots");
/** Reads the settings of this Mac and saves them. */
export const takeSnapshot = (name: string) => call<SnapshotEntry>("take_snapshot", { name });
export const deleteSnapshot = (id: number) => call<null>("delete_snapshot", { id });
/** Without `after`, the settings of this Mac are read for the comparison. */
export const compareSnapshots = (before: number, after: number | null) =>
  call<ComparisonReport>("compare_snapshots", { before, after });
/** Saves the last comparison and resolves with the name of the new file. */
export const saveComparison = (id: number, name: string) =>
  call<string>("save_comparison", { id, name });

/** Applies the rules to these observations and does nothing else. Rejects with `IpcError`. */
export const diagnose = (observations: Observations) =>
  call<Diagnosis>("diagnose", { observations });
/**
 * Saves the observations with their diagnosis and resolves with the name of the new file.
 * Rejects with `RecordingCommandError`.
 */
export const saveDiagnosis = (name: string, observations: Observations, events: EventLog) =>
  call<string>("save_diagnosis", { name, observations, events });
/** Reads a saved diagnosis as it was saved. Rejects with `RecordingCommandError`. */
export const readDiagnosis = (file: string) => call<SavedDiagnosis>("read_diagnosis", { file });

export type UpdateCommandError = UpdateError | IpcError;
/** Never fails: missing or broken settings read as the defaults. */
export const updateSettings = () => call<UpdateSettings>("update_settings");
/** Rejects with `UpdateCommandError`. */
export const saveUpdateSettings = (settings: UpdateSettings) =>
  call<UpdateSettings>("save_update_settings", { settings });
/** One request to the product page. Rejects with `UpdateCommandError`. */
export const checkUpdate = () => call<UpdateCheck>("check_update");
/**
 * Downloads, verifies and installs the update of the last check, and resolves with its
 * version. The app keeps running the old version until `restartApp`. Rejects with
 * `UpdateCommandError`, `BUSY` while a capture, relay, signal or change runs.
 */
export function installUpdate(onProgress: (progress: UpdateProgress) => void) {
  const channel = new Channel<UpdateProgress>(onProgress);
  return call<string>("install_update", { onProgress: channel });
}
/** Resolves never when it works. Rejects with `UpdateCommandError`. */
export const restartApp = () => call<null>("restart_app");

/** Folders, macOS version and the access to passive capture. Reads only. */
export const settingsInfo = () => call<SettingsInfo>("settings_info");

/**
 * Selects the recordings folder in Finder, or the nearest folder above it while it does
 * not exist yet. Creates nothing.
 */
export const revealFolder = () => call<null>("reveal_folder");
