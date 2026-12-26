import type { Page } from "@playwright/test";
import type {
  Adapter,
  SettingsInfo,
  CaptureBatch,
  CaptureRequest,
  ChangeCommandError,
  ChangePlan,
  ChangeReport,
  ChangeState,
  ComparisonReport,
  Diagnosis,
  Exported,
  GeneratorError,
  GeneratorPlan,
  GeneratorStatus,
  ImportCandidate,
  Neighbor,
  ObservedPacket,
  PingOffer,
  PingReport,
  PortOwner,
  Profile,
  ProfileList,
  Reception,
  RecordingError,
  RecordingList,
  RecordingStatus,
  RelayError,
  RelayPlan,
  RelayStatus,
  RouteAnswer,
  RouteEntry,
  SavedDiagnosis,
  RouteError,
  ScanError,
  ScanOffer,
  ScanReport,
  SecondaryCommandError,
  SecondaryOverview,
  SecondaryPlan,
  SecondaryReport,
  SessionError,
  SessionState,
  SnapshotError,
  SnapshotList,
  StoreError,
  StreamSnapshot,
  TcpOffer,
  TcpReport,
  UpdateCheck,
  UpdateError,
  UpdateProgress,
  UpdateSettings,
} from "../src/lib/contracts";
import {
  captureBatch,
  diagnoses,
  settingsInfo as settingsSamples,
} from "../src/lib/contracts.samples";

// A fake native side. All packets here are test values, never measurements.

interface FakeNative {
  adapters: Adapter[];
  routes: RouteEntry[] | RouteError;
  neighbors: Neighbor[] | RouteError;
  route: RouteAnswer | RouteError;
  startError: SessionError | null;
  snapshots: SnapshotList;
  /** Only Rust compares, so a test chooses the answer. */
  comparison: ComparisonReport | SnapshotError;
  /** The next refusal to take, delete or save. */
  snapshotError: SnapshotError | null;
  /** Of the next capture. */
  sessionId: number;
  profiles: ProfileList;
  /** The next refusal of a profile command that writes. */
  storeError: StoreError | null;
  /** The answer to a chosen file. Only Rust can read one. */
  importPreview: ImportCandidate[] | StoreError;
  exportError: RecordingError | null;
  offer: ScanOffer | ScanError;
  scanStartError: ScanError | null;
  report: ScanReport | null;
  pingOffer: PingOffer | ScanError;
  ping: PingReport | null;
  tcpOffer: TcpOffer | ScanError;
  tcp: TcpReport | null;
  /** The kind of the last offer, which a start and a cancel are for. */
  started: "SCAN" | "PING" | "TCP";
  changeState: ChangeState;
  plan: ChangePlan | ChangeCommandError;
  /** Without one, a change does not end. */
  changeReport: ChangeReport | ChangeCommandError | null;
  secondary: SecondaryOverview;
  secondaryPlan: SecondaryPlan | SecondaryCommandError;
  /** Without one, the step does not end. */
  secondaryReport: SecondaryReport | SecondaryCommandError | null;
  portOwners: PortOwner[];
  relayPlan: RelayPlan | RelayError;
  relayStart: RelayStatus | RelayError;
  /** The answer to a stop. */
  relayStop: RelayStatus | null;
  generatorPlan: GeneratorPlan | GeneratorError;
  generatorStart: GeneratorStatus | GeneratorError;
  /** The answer to a stop. */
  generatorStop: GeneratorStatus | null;
  /** The answer to the next questions for the state. */
  generatorStatus: GeneratorStatus | null;
  recordings: RecordingList;
  /** The answer to a start or a stop of a recording. */
  recording: RecordingStatus | RecordingError;
  exported: Exported | RecordingError;
  /** `null` fails. Only Rust knows the rules, so a test chooses the answer. */
  diagnosis: Diagnosis | null;
  saveError: RecordingError | null;
  /** The answer to `read_diagnosis`. Only Rust reads the file. */
  savedDiagnosis: SavedDiagnosis | RecordingError;
  updateSettings: UpdateSettings;
  updateCheck: UpdateCheck | UpdateError;
  /** The installed version, a refusal, or `null` for a download that does not end. */
  install: string | UpdateError | null;
  restartError: UpdateError | null;
  /** Only Rust reads the folders and the permission. */
  settingsInfo: SettingsInfo;
  calls: { command: string; args: Record<string, unknown> }[];
  deliver(batch: CaptureBatch): void;
  /** Reports progress of the running download. */
  progress(progress: UpdateProgress): void;
}
declare global {
  interface Window {
    fakeNative: FakeNative;
    /** Set before `open` for a test of the first start. */
    initialUpdateSettings?: UpdateSettings;
  }
}

export const SESSION_ID = 7;
export const PORT = 45_127;

export const adapter = (change: Partial<Adapter> = {}): Adapter => ({
  bsdName: "en7",
  present: true,
  hardwareName: "USB LAN",
  kind: "ETHERNET",
  mac: "02:00:00:00:00:01",
  hardwareMac: "02:00:00:00:00:01",
  link: "UP",
  speedBps: 1_000_000_000,
  ipv4: [{ address: "2.0.0.10", prefix: 24 }],
  gateway: null,
  defaultRoute: false,
  fingerprint: "ethernet/02:00:00:00:00:01",
  services: [],
  ...change,
});

/**
 * Opens the app. Nothing is sent to it until the test calls `deliver`. The app starts on
 * the overview; most tests are about the capture, so they go there unless told otherwise.
 */
export async function open(
  page: Page,
  startError: SessionError | null = null,
  adapters: Adapter[] = [adapter()],
  first: "capture" | "overview" = "capture",
) {
  await page.addInitScript(
    ({ adapters, startError, sessionId, diagnosis, settingsInfo }) => {
      const callbacks = new Map<number, (data: unknown) => void>();
      let nextCallback = 1;
      let channel = 0;
      let index = 0;
      let updateChannel = 0;
      let updateIndex = 0;
      const native: FakeNative = {
        adapters,
        routes: [],
        neighbors: [],
        route: { code: "INVALID_ADDRESS" },
        startError,
        snapshots: { snapshots: [], limit: 50, damagedFile: null },
        comparison: { code: "COMPARISON_NOT_FOUND" },
        snapshotError: null,
        sessionId,
        profiles: { profiles: [], damagedFile: null },
        storeError: null,
        importPreview: { code: "IMPORT_REJECTED", reason: { code: "MALFORMED" } },
        exportError: null,
        offer: { code: "ADAPTER_NOT_FOUND" },
        scanStartError: null,
        report: null,
        pingOffer: { code: "ADAPTER_NOT_FOUND" },
        ping: null,
        tcpOffer: { code: "ADAPTER_NOT_FOUND" },
        tcp: null,
        started: "SCAN",
        changeState: { recovery: null, lastChange: null, damagedRecord: null },
        plan: { code: "ADAPTER_NOT_FOUND" },
        changeReport: null,
        secondary: {
          record: null,
          ownership: null,
          damagedRecord: null,
          writeVerified: false,
        },
        secondaryPlan: { code: "ADAPTER_NOT_FOUND" },
        secondaryReport: null,
        portOwners: [],
        relayPlan: { code: "NO_CAPTURE" },
        relayStart: { code: "PLAN_REQUIRED" },
        relayStop: null,
        generatorPlan: { code: "INVALID_RATE" },
        generatorStart: { code: "PLAN_REQUIRED" },
        generatorStop: null,
        generatorStatus: null,
        recordings: { folder: "/recordings", files: [] },
        recording: { code: "NOT_RECORDING" },
        exported: { code: "RECORDING_NOT_FOUND" },
        diagnosis,
        saveError: null,
        savedDiagnosis: { code: "RECORDING_NOT_FOUND" },
        // Off, and the note of the first start seen, so that no other test meets them.
        updateSettings: window.initialUpdateSettings ?? { autoCheck: false, introSeen: true },
        updateCheck: { state: "CURRENT", current: "0.0.0-test" },
        install: null,
        restartError: null,
        settingsInfo,
        calls: [],
        deliver: (batch) => callbacks.get(channel)!({ message: batch, index: index++ }),
        progress: (progress) =>
          callbacks.get(updateChannel)!({ message: progress, index: updateIndex++ }),
      };
      window.fakeNative = native;
      // As Rust does it, but without its validation.
      const write = (change: (list: ProfileList["profiles"]) => ProfileList["profiles"]) => {
        if (native.storeError) throw native.storeError;
        native.profiles = { ...native.profiles, profiles: change(native.profiles.profiles) };
      };
      const answer = (command: string, args: Record<string, unknown>): unknown => {
        switch (command) {
          case "app_info":
            return { version: "0.0.0-test", os: "test", arch: "fake" };
          case "list_nics":
            return { adapters: native.adapters };
          case "read_routes":
            if ("code" in native.routes) throw native.routes;
            return native.routes;
          case "read_neighbors":
            if ("code" in native.neighbors) throw native.neighbors;
            return native.neighbors;
          case "lookup_route":
            if ("code" in native.route) throw native.route;
            return native.route;
          case "list_snapshots":
            return native.snapshots;
          case "take_snapshot": {
            if (native.snapshotError) throw native.snapshotError;
            const { snapshots } = native.snapshots;
            const id = Math.max(0, ...snapshots.map((entry) => entry.id)) + 1;
            const name = args.name as string;
            const entry = { id, name, takenUnixMillis: Date.UTC(2026, 11, 16, 3, 0, id) };
            native.snapshots = { ...native.snapshots, snapshots: [...snapshots, entry] };
            return entry;
          }
          case "delete_snapshot":
            if (native.snapshotError) throw native.snapshotError;
            native.snapshots = {
              ...native.snapshots,
              snapshots: native.snapshots.snapshots.filter(({ id }) => id !== args.id),
            };
            return null;
          case "compare_snapshots":
            if ("code" in native.comparison) throw native.comparison;
            return native.comparison;
          case "save_comparison":
            if (native.snapshotError) throw native.snapshotError;
            return `${args.name as string}.json`;
          case "start_capture":
            if (native.startError) throw native.startError;
            channel = (args.onBatch as { id: number }).id;
            index = 0;
            return native.sessionId;
          case "list_profiles":
            return native.profiles;
          case "create_profile": {
            const id = Math.max(0, ...native.profiles.profiles.map((stored) => stored.id)) + 1;
            write((list) => [...list, { id, profile: args.input as Profile }]);
            return id;
          }
          case "update_profile":
            write((list) =>
              list.map((stored) =>
                stored.id === args.id ? { ...stored, profile: args.input as Profile } : stored,
              ),
            );
            return null;
          case "delete_profile":
            write((list) => list.filter((stored) => stored.id !== args.id));
            return null;
          case "preview_profile_import":
            if ("code" in native.importPreview) throw native.importPreview;
            return native.importPreview;
          case "import_profiles": {
            if ("code" in native.importPreview) throw native.importPreview;
            const first = Math.max(0, ...native.profiles.profiles.map((stored) => stored.id)) + 1;
            const added = native.importPreview.map(({ profile }, at) => ({ id: first + at, profile }));
            write((list) => [...list, ...added]);
            return added.map(({ id }) => id);
          }
          case "export_profiles":
            if (native.exportError) throw native.exportError;
            return { folder: native.recordings.folder, file: `${args.name as string}.json` };
          case "offer_scan":
            if ("code" in native.offer) throw native.offer;
            native.started = "SCAN";
            return native.offer;
          case "offer_ping":
            if ("code" in native.pingOffer) throw native.pingOffer;
            native.started = "PING";
            return native.pingOffer;
          case "offer_tcp_check":
            if ("code" in native.tcpOffer) throw native.tcpOffer;
            native.started = "TCP";
            return native.tcpOffer;
          case "start_scan":
            if (native.scanStartError) throw native.scanStartError;
            if (native.started === "PING") return native.ping!.scanId;
            if (native.started === "TCP") return native.tcp!.scanId;
            return native.report!.scanId;
          case "scan_report":
            return native.report;
          case "ping_report":
            return native.ping;
          case "tcp_report":
            return native.tcp;
          case "cancel_scan":
            if (native.started === "PING") {
              native.ping = { ...native.ping!, state: "CANCELLED" };
              return null;
            }
            if (native.started === "TCP") {
              native.tcp = { ...native.tcp!, state: "CANCELLED" };
              return null;
            }
            native.report = { ...native.report!, state: "CANCELLED" };
            return native.report;
          case "change_state":
            return native.changeState;
          case "plan_change":
          case "plan_recovery":
            if ("code" in native.plan) throw native.plan;
            return native.plan;
          case "apply_change":
            if (!native.changeReport) return new Promise(() => {});
            if ("code" in native.changeReport) throw native.changeReport;
            return native.changeReport;
          case "dismiss_recovery":
            native.changeState = { ...native.changeState, recovery: null };
            return null;
          case "secondary_state":
            return native.secondary;
          case "plan_secondary":
          case "plan_secondary_removal":
            if ("code" in native.secondaryPlan) throw native.secondaryPlan;
            return native.secondaryPlan;
          case "apply_secondary":
            if (!native.secondaryReport) return new Promise(() => {});
            if ("code" in native.secondaryReport) throw native.secondaryReport;
            return native.secondaryReport;
          case "forget_secondary":
            native.secondary = { ...native.secondary, record: null, ownership: null };
            return null;
          case "port_owners":
            return native.portOwners;
          case "plan_relay":
            if ("code" in native.relayPlan) throw native.relayPlan;
            return native.relayPlan;
          case "start_relay":
            if ("code" in native.relayStart) throw native.relayStart;
            return native.relayStart;
          case "stop_relay":
            return native.relayStop;
          case "plan_generator":
            if ("code" in native.generatorPlan) throw native.generatorPlan;
            return native.generatorPlan;
          case "start_generator":
            if ("code" in native.generatorStart) throw native.generatorStart;
            return native.generatorStart;
          case "stop_generator":
            return native.generatorStop;
          case "generator_status":
            return native.generatorStatus;
          case "start_recording":
          case "stop_recording":
            if ("code" in native.recording) throw native.recording;
            return native.recording;
          case "list_recordings":
            return native.recordings;
          case "export_recording":
            if ("code" in native.exported) throw native.exported;
            return native.exported;
          case "diagnose":
            if (!native.diagnosis) throw "no answer";
            return native.diagnosis;
          case "save_diagnosis":
            if (native.saveError) throw native.saveError;
            return `${args.name as string}.json`;
          case "read_diagnosis":
            if ("code" in native.savedDiagnosis) throw native.savedDiagnosis;
            return native.savedDiagnosis;
          case "update_settings":
            return native.updateSettings;
          case "save_update_settings":
            native.updateSettings = args.settings as UpdateSettings;
            return native.updateSettings;
          case "check_update":
            if ("code" in native.updateCheck) throw native.updateCheck;
            return native.updateCheck;
          case "install_update":
            updateChannel = (args.onProgress as { id: number }).id;
            updateIndex = 0;
            if (native.install === null) return new Promise(() => {});
            if (typeof native.install !== "string") throw native.install;
            return native.install;
          case "restart_app":
            if (native.restartError) throw native.restartError;
            return null;
          case "settings_info":
            return native.settingsInfo;
          case "reveal_folder":
            return null;
          case "reveal_recording":
          case "stop_capture":
          case "ack_batch":
            return null;
          default:
            throw `unexpected command ${command}`;
        }
      };
      Object.assign(window, {
        __TAURI_INTERNALS__: {
          transformCallback(callback: (data: unknown) => void) {
            callbacks.set(nextCallback, callback);
            return nextCallback++;
          },
          unregisterCallback: (id: number) => callbacks.delete(id),
          async invoke(command: string, args: Record<string, unknown> = {}) {
            native.calls.push({ command, args: JSON.parse(JSON.stringify(args)) });
            return answer(command, args);
          },
        },
      });
    },
    {
      adapters,
      startError,
      sessionId: SESSION_ID,
      diagnosis: diagnoses.nothing.diagnosis,
      settingsInfo: settingsSamples[0]!,
    },
  );
  await page.goto("/");
  await page.getByText("v0.0.0-test").waitFor();
  if (first === "capture") await openCapture(page);
}

/** The menu button of the capture screen. */
export async function openCapture(page: Page) {
  await page.locator(".nav").getByRole("button", { name: "Free-D capture" }).click();
  await page.locator(".pageheading h1").getByText("Free-D capture").waitFor();
}

/** Changes what the fake native side answers from now on. */
export const setNative = (page: Page, change: Partial<FakeNative>) =>
  page.evaluate((change) => void Object.assign(window.fakeNative, change), change);

export const commands = async (page: Page, name: string) =>
  (await page.evaluate(() => window.fakeNative.calls)).filter(({ command }) => command === name);

export async function start(page: Page, change: { interface?: string } = {}) {
  if (change.interface) {
    await page.getByLabel("Network interface").selectOption(change.interface);
  }
  await page.getByLabel("UDP port", { exact: true }).fill(String(PORT));
  await page.getByLabel("Expected packets per second").fill("59.94");
  await page.getByRole("button", { name: "Start" }).click();
  await page.getByRole("button", { name: "Stop", exact: true }).waitFor();
  const [call] = await commands(page, "start_capture");
  return call!.args.request as CaptureRequest;
}

// The packets below were written by Rust: a valid D1 packet of camera 7, the same one
// with a wrong checksum, 29 bytes without the D1 header, and two bytes.
const [valid, badChecksum, badHeader, tooShort] = captureBatch.packets as ObservedPacket[];
const zero = { panDeg: 0, tiltDeg: 0, rollDeg: 0, xMm: 0, yMm: 0, zMm: 0 };
export const samples = {
  valid: valid!,
  badChecksum: badChecksum!,
  badHeader: badHeader!,
  tooShort: tooShort!,
  /** Camera 1 from another sender, the zero vector of the Free-D contract. */
  camera1: {
    ...valid!,
    flow: { ...valid!.flow, src: "2.0.0.21:50001" },
    payloadHex: `D101${"00".repeat(26)}6E`,
    d1: { ...valid!.d1!, ...zero, cameraId: 1, checksum: 0x6e },
  } satisfies ObservedPacket,
  /** A D1 header, but only four bytes. */
  cutOff: {
    ...tooShort!,
    payloadHex: "D1010203",
    d1Error: { code: "INVALID_LENGTH", actual: 4 },
  } satisfies ObservedPacket,
};

const stream = (packet: ObservedPacket, change: Partial<StreamSnapshot>): StreamSnapshot => ({
  key: { ...packet.flow, cameraId: packet.d1!.cameraId },
  activity: "ACTIVE",
  movement: "STATIC",
  validPackets: 1,
  checksumErrors: 0,
  recoveries: 0,
  lastSeenAgeMs: 8,
  windowMs: 2000,
  pps: 59.94,
  interarrivalJitterMs: 0.26,
  gapEstimate: { longIntervals: 0, unfilledSlots: 0 },
  pose: packet.d1,
  ...change,
});

/** Builds numbered batches of one session. */
export class Capture {
  private batch = 0;
  private seq = 0;
  private elapsedMs = 0;
  private lastMicros: number | null = null;
  private readonly counts = { validPackets: 0, checksumErrors: 0, otherPackets: 0 };

  constructor(private readonly page: Page) {}

  async deliver(
    packets: ObservedPacket[],
    options: {
      streams?: Partial<Record<"valid" | "camera1", Partial<StreamSnapshot>>>;
      state?: SessionState;
      stats?: Partial<CaptureBatch["stats"]>;
      reception?: Partial<Reception>;
      last?: boolean;
      advanceMs?: number;
      omittedPackets?: number;
      unattributedChecksumErrors?: number;
      gaps?: CaptureBatch["gaps"];
      recording?: CaptureBatch["recording"];
      relay?: CaptureBatch["relay"];
      source?: CaptureBatch["source"];
    } = {},
  ) {
    const from = this.elapsedMs;
    const advance = options.advanceMs ?? 100;
    this.elapsedMs += advance;
    const began = Date.UTC(2026, 0, 2, 3, 4, 5) * 1000;
    const numbered = packets.map((packet, index) => {
      const atMs = from + (advance * (index + 1)) / packets.length;
      const unixMicros = began + Math.round(atMs * 1000);
      return { ...packet, seq: ++this.seq, atMs, unixMicros };
    });
    this.lastMicros = numbered.at(-1)?.unixMicros ?? this.lastMicros;
    for (const { d1, d1Error } of numbered) {
      if (d1) this.counts.validPackets += 1;
      else if (d1Error?.code === "CHECKSUM_MISMATCH") this.counts.checksumErrors += 1;
      else this.counts.otherPackets += 1;
    }
    const { valid, camera1 } = options.streams ?? {};
    const batch = {
      ...captureBatch,
      batch: ++this.batch,
      last: options.last ?? false,
      elapsedMs: this.elapsedMs,
      source: options.source ?? { linkType: null, snaplen: null, clock: "APP" },
      packets: numbered,
      omittedPackets: options.omittedPackets ?? 0,
      gaps: options.gaps ?? [],
      recording: options.recording ?? null,
      relay: options.relay ?? null,
      stats: {
        sessionId: SESSION_ID,
        receivedPackets: this.seq,
        receivedBytes: this.seq * 29,
        lastReceivedUnixMicros: this.lastMicros,
        queueDrops: 0,
        kernelDrops: null,
        skippedFrames: null,
        ...(options.state ?? { state: "RUNNING" }),
        ...options.stats,
      },
      metrics: {
        // A test of silence states the signal. Only Rust has the rules for it.
        reception: {
          signal: this.seq === 0 ? "WAITING" : valid || camera1 ? "VALID_D1" : "NO_VALID_D1",
          lastPacketAgeMs: this.seq === 0 ? null : 0,
          ...this.counts,
          ...options.reception,
        },
        streams: [
          ...(camera1 ? [stream(samples.camera1, camera1)] : []),
          ...(valid ? [stream(samples.valid, valid)] : []),
        ],
        unattributedChecksumErrors: options.unattributedChecksumErrors ?? 0,
        evictedStreams: 0,
        untrackedPackets: 0,
      },
    } as CaptureBatch;
    await this.page.evaluate((batch) => window.fakeNative.deliver(batch), batch);
  }
}
