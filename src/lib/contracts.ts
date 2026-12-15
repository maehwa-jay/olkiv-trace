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
  | CaptureError;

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

export interface CaptureBatch {
  /** From 1, without gaps. */
  batch: number;
  last: boolean;
  /** Now, on the clock of `atMs`. */
  elapsedMs: number;
  packets: ObservedPacket[];
  /** Measured since the start, but not in any batch. Not drops. */
  omittedPackets: number;
  stats: SessionStats;
  metrics: MetricsSnapshot;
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
