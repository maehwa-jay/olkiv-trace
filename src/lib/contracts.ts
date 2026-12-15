// Mirrors the serialized Rust types. Change both sides together.
// `contracts.samples.ts` holds values written by Rust, which the type check compares with
// these types. `null` always means unknown or not set, never zero or false.

/** `trace_core::AppInfo` */
export interface AppInfo {
  version: string;
  os: string;
  arch: string;
}

// trace_net::inventory

export type AdapterKind = "ETHERNET" | "WIFI" | "VPN" | "VIRTUAL";
export type LinkState = "UP" | "DOWN" | "UNKNOWN";
export type Ipv4Method = "DHCP" | "STATIC" | "OTHER" | "UNKNOWN";

export interface Ipv4Assignment {
  address: string;
  prefix: number | null;
}

/** Settings saved in macOS, which can differ from the addresses in use. */
export interface NetworkService {
  id: string;
  name: string | null;
  enabled: boolean;
  ipv4Method: Ipv4Method;
  staticIpv4: Ipv4Assignment[];
  staticRouter: string | null;
}

export interface Adapter {
  bsdName: string | null;
  present: boolean;
  hardwareName: string | null;
  kind: AdapterKind;
  mac: string | null;
  hardwareMac: string | null;
  link: LinkState;
  speedBps: number | null;
  ipv4: Ipv4Assignment[];
  gateway: string | null;
  defaultRoute: boolean;
  fingerprint: string | null;
  services: NetworkService[];
}

export interface NicInventory {
  adapters: Adapter[];
}

export type InventoryError =
  | { code: "INTERFACE_LIST_UNAVAILABLE" }
  | { code: "NETWORK_STATE_UNAVAILABLE" }
  | { code: "NETWORK_SETTINGS_UNAVAILABLE" };

// trace_core::profile

export interface NicRef {
  fingerprint: string;
  label: string;
}

export interface Alias {
  address: string;
  name: string;
}

export interface Profile {
  name: string;
  nic: NicRef | null;
  /** `address/prefix` */
  ipv4: string | null;
  target: string | null;
  ports: number[];
  expectedRate: number | null;
  cameraId: number | null;
  aliases: Alias[];
}

/** Omitted values are not set. Rust validates every value. */
export type ProfileInput = Partial<Profile>;

export interface StoredProfile {
  id: number;
  profile: Profile;
}

export interface ProfileList {
  profiles: StoredProfile[];
  damagedFile: string | null;
}

export type CidrError =
  | { code: "INVALID_ADDRESS" }
  | { code: "INVALID_PREFIX" }
  | { code: "UNUSABLE_HOST" };

export type ProfileError =
  | { code: "INVALID_NAME" }
  | { code: "INVALID_NIC" }
  | { code: "INVALID_IPV4"; reason: CidrError }
  | { code: "INVALID_TARGET" }
  | { code: "INVALID_PORT"; port: number }
  | { code: "DUPLICATE_PORT"; port: number }
  | { code: "TOO_MANY_PORTS" }
  | { code: "INVALID_EXPECTED_RATE" }
  | { code: "INVALID_CAMERA_ID" }
  | { code: "INVALID_ALIAS"; index: number }
  | { code: "DUPLICATE_ALIAS"; index: number }
  | { code: "TOO_MANY_ALIASES" };

export type ImportError =
  | { code: "TOO_LARGE" }
  | { code: "MALFORMED" }
  | { code: "UNSUPPORTED_VERSION"; found: number }
  | { code: "INVALID_PROFILE"; index: number; reason: ProfileError };

export type StoreError =
  | { code: "INVALID_PROFILE"; reason: ProfileError }
  | { code: "PROFILE_NOT_FOUND"; id: number }
  | { code: "TOO_MANY_PROFILES" }
  | { code: "IMPORT_REJECTED"; reason: ImportError }
  | { code: "STORE_IN_USE" }
  | { code: "UNSUPPORTED_VERSION"; found: number }
  | { code: "STORAGE_FULL" }
  | { code: "STORAGE_FAILED"; osError: number | null };

// trace_core::freed and trace_core::metrics

export interface D1Frame {
  cameraId: number;
  panDeg: number;
  tiltDeg: number;
  rollDeg: number;
  xMm: number;
  yMm: number;
  zMm: number;
  zoomRaw: number;
  focusRaw: number;
  spare: [number, number];
  checksum: number;
}

export type D1Error =
  | { code: "INVALID_LENGTH"; actual: number }
  | { code: "INVALID_HEADER"; actual: number }
  | { code: "CHECKSUM_MISMATCH"; expected: number; actual: number };

export interface FlowKey {
  capturePoint: string;
  /** `address:port` */
  src: string;
  dst: { address: string | null; port: number };
}

export interface StreamKey extends FlowKey {
  cameraId: number;
}

export type Activity = "ACTIVE" | "QUIET" | "STALE" | "RECOVERED";
export type Movement = "UNKNOWN" | "MOVING" | "STATIC";

/** An estimate against the rate the user expects, not a count of lost packets. */
export interface GapEstimate {
  longIntervals: number;
  unfilledSlots: number;
}

export interface StreamSnapshot {
  key: StreamKey;
  activity: Activity;
  movement: Movement;
  validPackets: number;
  checksumErrors: number;
  recoveries: number;
  lastSeenAgeMs: number;
  windowMs: number;
  pps: number | null;
  interarrivalJitterMs: number | null;
  gapEstimate: GapEstimate | null;
}

export interface MetricsSnapshot {
  streams: StreamSnapshot[];
  unattributedChecksumErrors: number;
  evictedStreams: number;
  untrackedPackets: number;
}

// trace_capture and the capture commands

export type BindFailure =
  | "ADDRESS_IN_USE"
  | "ADDRESS_NOT_AVAILABLE"
  | "PERMISSION_DENIED"
  | "OTHER";

export type CaptureError =
  | { code: "MULTICAST_UNSUPPORTED" }
  | { code: "INTERFACE_NOT_FOUND"; name: string }
  | { code: "BIND_FAILED"; reason: BindFailure; osError: number | null }
  | { code: "SOCKET_FAILED"; osError: number | null }
  | { code: "PERMISSION_DENIED" }
  | { code: "INTERFACE_DOWN"; name: string }
  | { code: "FILTER_NAME_NOT_ALLOWED"; word: string }
  | { code: "FILTER_INVALID"; detail: string }
  | { code: "UNSUPPORTED_LINK_TYPE"; linkType: number }
  | { code: "PCAP_FAILED"; detail: string }
  | { code: "FILE_UNREADABLE"; osError: number | null }
  | { code: "FILE_INVALID"; detail: string }
  | { code: "WORKER_FAILED" };

/** `SessionError` in `src-tauri/src/capture.rs` */
export type SessionError =
  | { code: "INVALID_ADDRESS" }
  | { code: "INVALID_PORT" }
  | { code: "INVALID_EXPECTED_RATE" }
  | { code: "TOO_MANY_SESSIONS" }
  | { code: "SESSION_NOT_FOUND"; sessionId: number }
  | CaptureError
  | RecordingError;

export type SourceRequest =
  | { provider: "DIRECT_UDP"; address: string; port: number; interface: string | null }
  | { provider: "PCAP"; interface: string; filter: string | null; promiscuous: boolean };

export interface CaptureRequest {
  source: SourceRequest;
  expectedRate: number | null;
}

/** Exactly one of `d1` and `d1Error` is set. */
export interface ObservedPacket {
  /** From 1. Dropped packets use a number too. */
  seq: number;
  /** Since the start of the session. */
  atMs: number;
  unixMicros: number;
  flow: FlowKey;
  payloadHex: string;
  d1: D1Frame | null;
  d1Error: D1Error | null;
}

export interface SkippedFrames {
  fragmented: number;
  truncated: number;
  malformed: number;
  ipv6: number;
  otherProtocol: number;
}

export type SessionState =
  | { state: "RUNNING" }
  /** Held for an adapter change. */
  | { state: "PAUSED" }
  | { state: "STOPPED" }
  | { state: "FAILED"; error: CaptureError };

export type SessionStats = SessionState & {
  sessionId: number;
  receivedPackets: number;
  receivedBytes: number;
  queueDrops: number;
  kernelDrops: number | null;
  skippedFrames: SkippedFrames | null;
};

/** A time in which the app did not listen, on the clock of `atMs`. */
export interface CaptureGap {
  fromMs: number;
  /** `null` until the capture goes on. */
  toMs: number | null;
}

export interface CaptureBatch {
  /** From 1, without gaps. */
  batch: number;
  last: boolean;
  /** Now, on the clock of `atMs`. */
  elapsedMs: number;
  packets: ObservedPacket[];
  /** Measured since the start, but not in any batch. Not drops. */
  omittedPackets: number;
  gaps: CaptureGap[];
  /** The running or the last recording of this session. */
  recording: RecordingStatus | null;
  stats: SessionStats;
  metrics: MetricsSnapshot;
}

// trace_capture::record, folder and export

export type RecordingState =
  | { state: "RECORDING" }
  | { state: "STOPPED" }
  | { state: "SIZE_LIMIT_REACHED" }
  | { state: "FAILED"; error: StorageError };

/** `PAYLOADS` are UDP payloads without frames. */
export type FileKind = "PCAP" | "PAYLOADS" | "CSV" | "JSON";

export type RecordingStatus = RecordingState & {
  /** A name in the recordings folder, never a path. */
  file: string;
  kind: FileKind;
  records: number;
  bytes: number;
  maxBytes: number;
  /** Captured while recording, but not in the file. */
  missed: number;
};

export type RecordingError =
  | { code: "INVALID_NAME" }
  | { code: "NAME_TAKEN"; file: string }
  | { code: "INVALID_SIZE_LIMIT" }
  | { code: "ALREADY_RECORDING" }
  | { code: "NOT_RECORDING" }
  | { code: "RECORDING_NOT_FOUND" }
  | { code: "STILL_RECORDING" }
  | { code: "RECORDING_INVALID" }
  | StorageError;

export interface FolderEntry {
  file: string;
  kind: FileKind;
  bytes: number;
  modifiedUnixMillis: number;
  /** Being written right now. */
  active: boolean;
}

export interface RecordingList {
  folder: string;
  files: FolderEntry[];
}

export type ExportFormat = "CSV" | "JSON";

export interface Exported {
  file: string;
  packets: number;
  /** Left out, because they hold no usable UDP. `null` for a recording without frames. */
  skippedFrames: SkippedFrames | null;
  /** The recording is damaged or cut off, and the export ends there. */
  incomplete: boolean;
}

// trace_net::scan and trace_core::scan

export interface ScanRequest {
  /** BSD name. */
  interface: string;
  /** One IPv4 address, or `address/prefix`. */
  range: string;
}

/** What the user is asked to approve. Nothing has been sent for it. */
export interface ScanOffer {
  token: string;
  interface: string;
  addresses: string[];
  /** Addresses of the range that are left out. */
  excluded: string[];
  expiresInSeconds: number;
}

export type TargetError =
  | { code: "INVALID_RANGE" }
  | { code: "TOO_MANY_ADDRESSES"; limit: number }
  | { code: "OFF_LINK" }
  | { code: "NOTHING_TO_PROBE" };

export type ScanError =
  | { code: "ADAPTERS_UNAVAILABLE"; reason: InventoryError }
  | { code: "ADAPTER_NOT_FOUND" }
  | { code: "VPN_UNSUPPORTED" }
  | { code: "LINK_DOWN" }
  | { code: "NO_SUBNET" }
  | { code: "INVALID_TARGETS"; reason: TargetError }
  | { code: "NOT_DIRECT"; address: string }
  | { code: "ROUTE_UNAVAILABLE"; osError: number | null }
  | { code: "SOCKET_FAILED"; osError: number | null }
  | { code: "APPROVAL_REQUIRED" }
  | { code: "APPROVAL_EXPIRED" }
  | { code: "ALREADY_RUNNING" }
  | { code: "WORKER_FAILED" };

export type UnknownReason =
  | { code: "NO_REPLY" }
  | { code: "SEND_FAILED"; osError: number | null }
  | { code: "INTERRUPTED" }
  | { code: "NOT_PROBED" };

/** `UNKNOWN` never means that the address is free or the device is off. */
export type Finding =
  | { status: "REPLIED"; rttMs: number }
  | { status: "ARP_ONLY" }
  | { status: "UNKNOWN"; reason: UnknownReason };

export type ArpEvidence =
  /** `cached`: the same entry existed before the probe. */
  | { state: "PRESENT"; mac: string; cached: boolean | null }
  | { state: "ABSENT" }
  | { state: "UNKNOWN" };

export type ProbeResult = Finding & {
  address: string;
  arp: ArpEvidence;
  unixMicros: number;
};

export type ScanState =
  | { state: "RUNNING" }
  | { state: "COMPLETED" }
  | { state: "CANCELLED" }
  | { state: "FAILED"; error: ScanError };

export type ScanReport = ScanState & {
  scanId: number;
  interface: string;
  targetCount: number;
  /** In the order in which they were settled. */
  results: ProbeResult[];
};

// trace_net::change and the change commands

export type StorageError =
  | { code: "STORE_IN_USE" }
  | { code: "UNSUPPORTED_VERSION"; found: number }
  | { code: "STORAGE_FULL" }
  | { code: "STORAGE_FAILED"; osError: number | null };

/** As typed. Rust validates it. */
export type RequestedSettings =
  | { method: "DHCP" }
  | { method: "STATIC"; address: string; router: string | null };

export interface ChangeRequest {
  /** BSD name. */
  interface: string;
  settings: RequestedSettings;
}

export type Ipv4Settings =
  | { method: "DHCP"; clientId: string | null }
  /** `address/prefix` */
  | { method: "STATIC"; address: string; router: string | null };

export interface ObservedIpv4 {
  /** Saved settings. `null` when TRACE cannot express them. */
  settings: Ipv4Settings | null;
  addresses: Ipv4Assignment[];
  gateway: string | null;
  defaultRoute: boolean;
  dhcpLease: boolean | null;
}

export interface AdapterIdentity {
  interface: string;
  fingerprint: string;
  serviceId: string;
}

export type ChangeWarning =
  | { code: "DNS_MAY_CHANGE" }
  | { code: "PUBLIC_ADDRESS" }
  | { code: "SAVED_SUBNET_OVERLAP"; service: string }
  | { code: "SUBNET_OVERLAP"; interface: string }
  | { code: "REMOTE_SESSION_UNKNOWN" };

/** What the user is asked to confirm. Nothing has been written for it. */
export interface ChangePlan {
  token: string;
  expiresInSeconds: number;
  kind: "CHANGE" | "RECOVERY";
  adapter: AdapterIdentity;
  serviceName: string | null;
  before: ObservedIpv4;
  desired: Ipv4Settings;
  /** Needs an approval of its own. */
  defaultRoute: "MAY_BE_ADDED" | "MAY_BE_REMOVED" | "MAY_CHANGE" | null;
  warnings: ChangeWarning[];
}

export type Refusal = "PERMISSION_DENIED" | "SETTINGS_BUSY" | "ADAPTER_CHANGED";

/** Nothing was written. */
export type ChangeError =
  | { code: "INVALID_ADDRESS"; reason: CidrError }
  | { code: "INVALID_ROUTER" }
  | { code: "STATE_UNAVAILABLE"; reason: InventoryError }
  | { code: "ADAPTER_NOT_FOUND" }
  | { code: "NOT_ETHERNET"; kind: AdapterKind }
  | { code: "NO_IDENTITY" }
  | { code: "LINK_NOT_UP"; link: LinkState }
  | { code: "AMBIGUOUS_SERVICE"; enabled: number }
  | { code: "SEVERAL_ADDRESSES" }
  | { code: "UNSUPPORTED_SETTINGS" }
  | { code: "SETTINGS_NOT_IN_USE" }
  | { code: "REMOTE_SESSION" }
  | { code: "SUBNET_OVERLAP"; interface: string }
  | { code: "NO_CHANGE" }
  | { code: "PLAN_REQUIRED" }
  | { code: "PLAN_EXPIRED" }
  | { code: "DEFAULT_ROUTE_APPROVAL_REQUIRED" }
  | { code: "ADAPTER_CHANGED" }
  | { code: "STALE_PLAN" }
  | { code: "REFUSED"; reason: Refusal }
  | { code: "SNAPSHOT_FAILED"; reason: StorageError }
  | { code: "RECOVERY_PENDING" }
  | { code: "NOTHING_TO_RECOVER" };

/** `ChangeCommandError` in `src-tauri/src/change.rs` */
export type ChangeCommandError =
  | { code: "RECORD_UNAVAILABLE"; reason: StorageError }
  | ChangeError;

export type ChangeFailure =
  | { code: "REFUSED"; reason: Refusal }
  | { code: "WRITE_FAILED"; osError: number | null }
  | { code: "ADAPTER_LOST" }
  | { code: "STATE_UNAVAILABLE"; reason: InventoryError }
  | { code: "NOT_SAVED" }
  | { code: "NOT_IN_USE" }
  | { code: "CHANGED_ELSEWHERE" };

export type Restoration =
  | { status: "VERIFIED" }
  | { status: "FAILED"; cause: ChangeFailure }
  | { status: "UNKNOWN"; cause: ChangeFailure };

export type ChangeOutcome =
  | { outcome: "STATIC_IN_USE" }
  | { outcome: "DHCP_WITH_LEASE" }
  | { outcome: "DHCP_WITHOUT_LEASE" }
  | { outcome: "NOT_APPLIED"; cause: ChangeFailure }
  | { outcome: "FAILED"; cause: ChangeFailure; rollback: Restoration }
  | { outcome: "RECOVERY"; result: Restoration };

export type ChangeReport = ChangeOutcome & {
  transactionId: string;
  /** State after the change. `null` when it could not be read or the adapter is gone. */
  observed: ObservedIpv4 | null;
  /** The result could not be stored. */
  recordError: StorageError | null;
};

export interface ChangeRecord {
  transactionId: string;
  unixMillis: number;
  state: "PENDING" | "APPLIED" | "NOT_APPLIED" | "RESTORED" | "DISMISSED";
  adapter: AdapterIdentity;
  serviceName: string | null;
  original: Ipv4Settings;
  before: ObservedIpv4;
  desired: Ipv4Settings;
}

export interface RecoveryOffer {
  record: ChangeRecord;
  current: "ORIGINAL" | "DESIRED" | "OTHER" | "ADAPTER_MISSING" | "UNKNOWN";
}

export interface ChangeState {
  /** A change that did not end cleanly and waits for a decision of the user. */
  recovery: RecoveryOffer | null;
  lastChange: ChangeRecord | null;
  damagedRecord: string | null;
}
