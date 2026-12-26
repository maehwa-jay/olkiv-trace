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

// trace_net::route

export type NextHop =
  /** `null` for a gateway that is not an IPv4 address. */
  | { kind: "GATEWAY"; address: string | null }
  | { kind: "DIRECT" }
  /** macOS discards what takes this route. */
  | { kind: "BLOCKED" };

/** `0.0.0.0` with prefix 0 is a default route. There can be several. */
export interface RouteEntry {
  destination: string;
  prefix: number | null;
  nextHop: NextHop;
  interface: string | null;
  /** Only for sockets bound to the interface. */
  scoped: boolean;
  /** A copy that macOS made of a wider route for one address. */
  cloned: boolean;
}

/** What macOS would do with a packet to `target`. Nothing was sent to find out. */
export type RouteAnswer = { target: string } & (
  | {
      state: "ROUTED";
      route: RouteEntry;
      /** Equal to the target for an address of this Mac. */
      source: string | null;
    }
  | { state: "NO_ROUTE" }
);

/** An entry of the ARP cache. No state tells whether the device is on. */
export interface Neighbor {
  address: string;
  interface: string | null;
  mac: string | null;
  state: "LEARNED" | "EXPIRED" | "PERMANENT" | "INCOMPLETE" | "UNKNOWN";
  /** A broadcast or multicast address, so not one device. */
  group: boolean;
}

export type RouteError =
  | { code: "INVALID_ADDRESS" }
  | { code: "READ_FAILED"; osError: number | null };

// trace_core::snapshot and src-tauri/src/snapshots.rs

export interface SnapshotEntry {
  id: number;
  name: string;
  takenUnixMillis: number;
}

export interface SnapshotList {
  /** In the order in which they were taken. */
  snapshots: SnapshotEntry[];
  limit: number;
  damagedFile: string | null;
}

/** `UNKNOWN` when at least one side did not report the value. */
export type DifferenceKind = "ADDED" | "REMOVED" | "CHANGED" | "SAME" | "UNKNOWN";

/** Both sides of one item. `null` is unknown, an empty list is none. */
export interface Difference<T> {
  kind: DifferenceKind;
  before: T[] | null;
  after: T[] | null;
}

export type SnapshotField =
  | "INTERFACE"
  | "PRESENT"
  | "LINK"
  /** Bits per second. Only wired adapters with a link have one. */
  | "SPEED"
  | "ADDRESS"
  /** `DHCP`, `STATIC`, `OTHER` or `DISABLED`. */
  | "METHOD"
  | "GATEWAY"
  | "DNS"
  | "PRIMARY";

export interface FieldDifference extends Difference<string> {
  field: SnapshotField;
  /** The address or the name of the service, where an adapter can have several. */
  key: string | null;
}

export interface AdapterDifference {
  interface: string | null;
  label: string | null;
  /** Why both sides are taken for the same adapter. `NONE`: it is on one side only. */
  matched: "HARDWARE" | "SERVICE" | "NAME" | "NONE";
  kind: DifferenceKind;
  fields: FieldDifference[];
}

export interface RouteVia {
  hop: NextHop;
  interface: string | null;
}

export interface RouteDifference extends Difference<RouteVia> {
  destination: string;
  prefix: number | null;
  scoped: boolean;
}

export interface ComparedSide {
  /** `null` for the configuration that was read for the comparison. */
  snapshot: SnapshotEntry | null;
  takenUnixMillis: number;
}

export interface ComparisonReport {
  id: number;
  before: ComparedSide;
  after: ComparedSide;
  comparison: {
    adapters: AdapterDifference[];
    dns: Difference<string>;
    routes: RouteDifference[];
    /** False when a side has no route table. */
    routesKnown: boolean;
  };
}

export type SnapshotError =
  | { code: "ADAPTERS_UNAVAILABLE"; reason: InventoryError }
  | { code: "COMPARISON_NOT_FOUND" }
  | { code: "INVALID_SNAPSHOT_NAME" }
  | { code: "SNAPSHOT_NOT_FOUND"; id: number }
  | { code: "TOO_MANY_SNAPSHOTS"; limit: number }
  | StorageError
  | RecordingError;

// trace_core::profile

export interface NicRef {
  fingerprint: string;
  label: string;
}

export interface Alias {
  address: string;
  name: string;
}

/** A record for a relay. It starts nothing. */
export interface RelaySettings {
  /** Address of this Mac that the capture receives on. */
  listen: string;
  sender: string;
  /** Address of this Mac to send from. */
  source: string;
  destination: string;
  destinationPort: number;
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
  /** Left out when not set, as in profiles from before relays. */
  relay?: RelaySettings | null;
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
  | { code: "TOO_MANY_ALIASES" }
  | {
      code: "INVALID_RELAY";
      field: "LISTEN" | "SENDER" | "SOURCE" | "DESTINATION" | "DESTINATION_PORT";
    };

export type ImportError =
  | { code: "TOO_LARGE" }
  | { code: "MALFORMED" }
  | { code: "UNSUPPORTED_VERSION"; found: number }
  | { code: "INVALID_PROFILE"; index: number; reason: ProfileError };

/** Largest document that an import accepts. */
export const MAX_IMPORT_BYTES = 4_194_304;

/** One profile of a document, before it is imported. */
export interface ImportCandidate {
  profile: Profile;
  /** A saved profile has this name. */
  nameSaved: boolean;
  /** Another profile of the document has this name. */
  nameRepeated: boolean;
}

/** The file that an export wrote. */
export interface ProfileExport {
  /** Only for display. */
  folder: string;
  file: string;
}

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
  /** The last valid frame. `null` from 1.5 s after it. */
  pose: D1Frame | null;
}

/** What arrives right now, over all streams. */
export type Signal = "WAITING" | "UDP_STOPPED" | "NO_VALID_D1" | "VALID_D1";

/** Every observed datagram is in exactly one of the three counters. */
export interface Reception {
  signal: Signal;
  lastPacketAgeMs: number | null;
  validPackets: number;
  checksumErrors: number;
  /** Not D1 by its length or header. */
  otherPackets: number;
}

export interface MetricsSnapshot {
  reception: Reception;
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
  /** On the wall clock. `null` before the first packet. */
  lastReceivedUnixMicros: number | null;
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

/** How the capture sees the traffic. */
export interface SourceFacts {
  /** `null` for a capture that never sees frames, here and below. */
  linkType: "ETHERNET" | "LOOPBACK" | "RAW_IP" | null;
  snaplen: number | null;
  /** Who states the time of the packets: macOS at the capture, or TRACE at the read. */
  clock: "KERNEL" | "APP";
}

export interface CaptureBatch {
  /** From 1, without gaps. */
  batch: number;
  last: boolean;
  /** Now, on the clock of `atMs`. */
  elapsedMs: number;
  source: SourceFacts;
  packets: ObservedPacket[];
  /** Measured since the start, but not in any batch. Not drops. */
  omittedPackets: number;
  gaps: CaptureGap[];
  /** The running or the last recording of this session. */
  recording: RecordingStatus | null;
  /** The running or the last relay of this session. */
  relay: RelayStatus | null;
  stats: SessionStats;
  metrics: MetricsSnapshot;
}

// trace_capture::relay and trace_net::ports

/** As typed. Where the relay receives follows from its capture. */
export interface RelayRequest {
  /** The only address whose datagrams are handed on. */
  sender: string;
  /** Address of this Mac to send from. */
  source: string;
  destination: string;
  destinationPort: number;
}

export interface RelayPath {
  /** `address:port` */
  listen: string;
  receiveInterface: string;
  sender: string;
  interface: string;
  source: string;
  /** `address:port` */
  destination: string;
}

/** What the user is asked to confirm. Nothing has been sent for it. */
export interface RelayPlan {
  token: string;
  expiresInSeconds: number;
  path: RelayPath;
}

export type RelayField = "SENDER" | "SOURCE" | "DESTINATION";

export type RelayError =
  | { code: "NO_CAPTURE" }
  | { code: "PASSIVE_CAPTURE" }
  | { code: "LISTEN_ADDRESS_REQUIRED" }
  | { code: "INVALID_ADDRESS"; field: RelayField }
  | { code: "INVALID_PORT" }
  | { code: "NOT_UNICAST"; field: RelayField }
  | { code: "OWN_ADDRESS"; field: RelayField; interface: string }
  | { code: "DESTINATION_IS_SENDER" }
  | { code: "ADDRESS_NOT_LOCAL"; address: string }
  | { code: "AMBIGUOUS_ADDRESS"; address: string }
  | { code: "ADAPTER_UNSUITABLE"; interface: string; kind: AdapterKind }
  | { code: "LINK_DOWN"; interface: string }
  | { code: "SUBNET_UNKNOWN"; interface: string }
  | { code: "OUTSIDE_SUBNET" }
  | { code: "NOT_DIRECT" }
  | { code: "ADAPTERS_UNAVAILABLE"; reason: InventoryError }
  | { code: "ROUTE_UNAVAILABLE"; osError: number | null }
  | { code: "PLAN_REQUIRED" }
  | { code: "PLAN_EXPIRED" }
  | { code: "PATH_CHANGED" }
  | { code: "ALREADY_RUNNING" }
  | { code: "GENERATOR_RUNNING" }
  | { code: "ADAPTER_BUSY" }
  | { code: "SOCKET_FAILED"; osError: number | null }
  | { code: "WORKER_FAILED" };

export type RelayStopReason =
  | { code: "REQUESTED" }
  | { code: "CAPTURE_ENDED" }
  | { code: "ADAPTER_CHANGE" }
  | { code: "PATH_LOST"; error: RelayError }
  | { code: "WORKER_FAILED" };

export type RelayState = { state: "RUNNING" } | { state: "STOPPED"; reason: RelayStopReason };

export type RelayStatus = RelayState & {
  path: RelayPath;
  sourcePort: number;
  /** Accepted by macOS for sending. Never a receipt of the destination. */
  sent: number;
  sentBytes: number;
  sendErrors: number;
  lastSendError: number | null;
  /** From another address than the allowed sender. */
  filtered: number;
  queueDrops: number;
};

/** A program of this user that holds a UDP port. */
export interface PortOwner {
  pid: number;
  name: string | null;
}

// trace_core::signal and trace_capture::generator

export type SignalAxis = "PAN" | "TILT" | "ROLL" | "X" | "Y" | "Z";

/** `travel` leads from the typed value to the far end, there and back in each period. */
export type SignalPattern =
  | { kind: "FIXED" }
  /** `travel` in degrees or millimetres. */
  | { kind: "AXIS"; axis: SignalAxis; travel: number; periodSeconds: number }
  | { kind: "ZOOM_FOCUS"; travel: number; periodSeconds: number };

export interface D1Values {
  cameraId: number;
  panDeg: number;
  tiltDeg: number;
  rollDeg: number;
  xMm: number;
  yMm: number;
  zMm: number;
  zoomRaw: number;
  focusRaw: number;
}

export interface GeneratorRequest {
  /** Address of this Mac to send from. It decides the adapter. */
  source: string;
  destination: string;
  destinationPort: number;
  signal: D1Values & {
    pattern: SignalPattern;
    /** Packets per second. */
    rate: number;
    seconds: number;
  };
}

export interface GeneratorPath {
  interface: string;
  source: string;
  /** `address:port` */
  destination: string;
}

export interface TestSignal {
  /** Where the pattern starts. */
  values: D1Values;
  pattern: SignalPattern;
  rate: number;
  seconds: number;
  /** Planned for the whole time. */
  packets: number;
}

/** What the user is asked to confirm. Nothing has been sent for it. */
export interface GeneratorPlan {
  token: string;
  expiresInSeconds: number;
  path: GeneratorPath;
  signal: TestSignal;
}

export type D1Field = "CAMERA_ID" | SignalAxis | "ZOOM" | "FOCUS";

/** The path follows the rules of a relay. */
export type GeneratorError =
  | { code: "RELAY_RUNNING" }
  | { code: "VALUE_OUT_OF_RANGE"; field: D1Field }
  | { code: "INVALID_RATE" }
  | { code: "INVALID_DURATION" }
  | { code: "INVALID_PERIOD" }
  | RelayError;

export type GeneratorStopReason =
  | { code: "REQUESTED" }
  | { code: "COMPLETED" }
  | { code: "PAGE_CLOSED" }
  | { code: "ADAPTER_CHANGE" }
  | { code: "PATH_LOST"; error: RelayError }
  | { code: "SEND_FAILED"; osError: number | null }
  /** This Mac slept or stood still. */
  | { code: "INTERRUPTED" }
  | { code: "WORKER_FAILED" };

export type GeneratorState =
  | { state: "RUNNING" }
  | { state: "STOPPED"; reason: GeneratorStopReason };

export type GeneratorStatus = GeneratorState & {
  path: GeneratorPath;
  signal: TestSignal;
  sourcePort: number;
  startedUnixMicros: number;
  /** `null` while it runs. */
  endedUnixMicros: number | null;
  /** Accepted by macOS for sending. Never a receipt of the destination. */
  sent: number;
  sendErrors: number;
  /** Not sent, because their turn had passed. */
  skipped: number;
};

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
  /** A file in the folder that is not a saved diagnosis. */
  | { code: "NOT_A_DIAGNOSIS" }
  /** A saved diagnosis of a newer or unknown format version. */
  | { code: "UNSUPPORTED_DIAGNOSIS"; found: number }
  /** Says it is a saved diagnosis, but cannot be read as one. */
  | { code: "DIAGNOSIS_DAMAGED" }
  /** An event log that the UI cannot have made. */
  | { code: "INVALID_EVENTS" }
  | { code: "FILE_TOO_LARGE"; maxBytes: number }
  | StorageError;

export interface FolderEntry {
  file: string;
  kind: FileKind;
  bytes: number;
  modifiedUnixMillis: number;
  /** Being written right now. */
  active: boolean;
  /** A diagnosis saved by TRACE, judged from the start of the file alone. */
  diagnosis: boolean;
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

export type PortError =
  | { code: "NO_PORTS" }
  | { code: "TOO_MANY_PORTS"; limit: number }
  | { code: "INVALID_PORT"; port: number }
  | { code: "DUPLICATE_PORT"; port: number };

export type ScanError =
  | { code: "ADAPTERS_UNAVAILABLE"; reason: InventoryError }
  | { code: "ADAPTER_NOT_FOUND" }
  | { code: "VPN_UNSUPPORTED" }
  | { code: "LINK_DOWN" }
  | { code: "NO_SUBNET" }
  | { code: "INVALID_TARGETS"; reason: TargetError }
  | { code: "INVALID_PORTS"; reason: PortError }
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

export interface PingRequest {
  interface: string;
  /** One IPv4 address. */
  address: string;
}

/** What the user is asked to approve. Nothing has been sent for it. */
export interface PingOffer {
  token: string;
  interface: string;
  address: string;
  expiresInSeconds: number;
}

export type PingOutcome =
  | { status: "REPLIED"; rttMs: number }
  /** Not proof of a loss: the device may ignore pings or answer late. */
  | { status: "NO_REPLY" }
  | { status: "SEND_FAILED"; osError: number | null }
  | { status: "INTERRUPTED" };

export type PingSample = PingOutcome & {
  /** Time of the request since the start of the ping. */
  atMs: number;
  unixMicros: number;
};

export type PingReport = ScanState & {
  scanId: number;
  interface: string;
  address: string;
  /** Includes a request that still waits for its answer. */
  sent: number;
  replied: number;
  /** `null` without a reply. */
  rtt: { minMs: number; avgMs: number; maxMs: number } | null;
  samples: PingSample[];
};

export interface TcpRequest {
  interface: string;
  /** One IPv4 address. */
  address: string;
  ports: number[];
}

/** What the user is asked to approve. Nothing has been sent for it. */
export interface TcpOffer {
  token: string;
  interface: string;
  address: string;
  ports: number[];
  expiresInSeconds: number;
}

/** `OPEN` says nothing about a login or a working service. */
export type PortStatus =
  | { status: "OPEN" }
  | { status: "REFUSED" }
  | { status: "TIMED_OUT" }
  | { status: "UNREACHABLE"; osError: number | null }
  | { status: "FAILED"; osError: number | null }
  | { status: "NOT_CHECKED" };

export type PortResult = PortStatus & { port: number; unixMicros: number };

export type TcpReport = ScanState & {
  scanId: number;
  interface: string;
  address: string;
  ports: number[];
  /** In the order in which they were settled. */
  results: PortResult[];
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
  /** Something that a secondary address must not touch is gone or different. */
  | { code: "ORIGINAL_AFFECTED" }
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

// trace_net::secondary

export interface SecondaryRequest {
  interface: string;
  /** `address/prefix` */
  address: string;
  /** The device the address is for. It has to be in the new subnet. */
  target: string | null;
}

export interface NewService {
  name: string;
  /** `address/prefix` */
  address: string;
}

/** What the user is asked to confirm. Nothing has been written for it. */
export interface SecondaryPlan {
  token: string;
  expiresInSeconds: number;
  kind: "ADD" | "REMOVE";
  adapter: AdapterIdentity;
  /** Service the adapter already has. It is not written. */
  serviceName: string | null;
  before: ObservedIpv4;
  service: NewService;
  /** Subnet that becomes, or no longer is, directly connected. */
  route: string;
  defaultInterface: string | null;
  /** `null` means unknown. */
  nameServers: string[] | null;
  warnings: ChangeWarning[];
}

/** The recorded service compared with this Mac. Only the first two are certain. */
export type Ownership =
  | "IN_USE"
  | "NOT_IN_USE"
  | "NOT_FOUND"
  | "CHANGED"
  | "ADAPTER_MISSING"
  | "ADAPTER_CHANGED"
  | "UNKNOWN";

/** Nothing was written. */
export type SecondaryCommandError =
  | { code: "WRITE_LOCKED" }
  | { code: "ADDRESS_IN_USE"; interface: string }
  | { code: "INVALID_TARGET" }
  | { code: "TARGET_OUTSIDE" }
  | { code: "ALREADY_ADDED" }
  | { code: "NOTHING_ADDED" }
  | { code: "NOT_OWNED"; ownership: Ownership }
  | { code: "STILL_OWNED" }
  | { code: "RELAY_RUNNING" }
  | { code: "NOT_CREATED"; osError: number | null }
  | ChangeCommandError;

export type SecondaryOutcome =
  | { outcome: "ADDED" }
  | { outcome: "NOT_ADDED"; cause: ChangeFailure }
  | { outcome: "ADD_FAILED"; cause: ChangeFailure; removal: Restoration }
  | { outcome: "REMOVAL"; result: Restoration };

export type SecondaryReport = SecondaryOutcome & {
  transactionId: string;
  observed: ObservedIpv4 | null;
  /** The result could not be stored. */
  recordError: StorageError | null;
};

export interface OwnershipRecord {
  transactionId: string;
  unixMillis: number;
  state: "PENDING" | "ADDED" | "NOT_ADDED" | "REMOVED" | "FORGOTTEN";
  owned: { adapter: AdapterIdentity; serviceId: string; service: NewService };
  serviceName: string | null;
  before: ObservedIpv4;
}

/** `SecondaryOverview` in `src-tauri/src/change.rs` */
export interface SecondaryOverview {
  /** The address that TRACE added and that is not settled. */
  record: OwnershipRecord | null;
  ownership: Ownership | null;
  damagedRecord: string | null;
  /** False until macOS has accepted a change of settings from this app. */
  writeVerified: boolean;
}

// trace_core::diagnosis

/** The adapter of the capture, as macOS reports it now. */
export type AdapterFacts =
  | { state: "UNREADABLE"; name: string }
  | { state: "ABSENT"; name: string }
  | {
      state: "PRESENT";
      name: string;
      link: LinkState;
      speedBps: number | null;
      ipv4: Ipv4Assignment[];
    };

export type ProbeOutcome =
  | { code: "REPLIED"; rttMs: number }
  | { code: "ARP_ONLY" }
  | { code: "NO_REPLY" }
  | { code: "SEND_FAILED"; osError: number | null };

export interface CaptureFacts {
  provider: SourceRequest["provider"];
  state: "RUNNING" | "HELD" | "ENDED" | "FAILED" | "PERMISSION_DENIED";
  /** Without interruption. */
  listenedMs: number;
  receivedPackets: number;
  lastPacket: { kind: "D1" | "INVALID_D1" | "OTHER"; ageMs: number } | null;
  validPackets: number;
  checksumErrors: number;
  lastValidAgeMs: number | null;
  /** One entry for each D1 stream that is not stale. */
  streamDestinations: (string | null)[];
  /** The running or the last relay. `sent` is no receipt of the destination. */
  relay: { destination: string; running: boolean; sent: number } | null;
}

/** Stated by the operator. TRACE cannot verify it. */
export type CapturePoint = "SWITCH_PORT" | "MIRROR_PORT" | "TAP" | "SENDER_HOST" | "RECEIVER_HOST";

export interface OperatorAnswer {
  reacts: boolean;
  unixMillis: number;
}

export interface Observations {
  adapter: AdapterFacts | null;
  /** As typed. */
  target: string | null;
  /** The settled probe of the target through the adapter. */
  probe: { outcome: ProbeOutcome; unixMicros: number; ageMs: number } | null;
  capture: CaptureFacts | null;
  capturePoint: CapturePoint | null;
  application: OperatorAnswer | null;
}

export type Stage = "LINK" | "REACHABILITY" | "UDP" | "D1" | "RECEIVER_HOST" | "APPLICATION";
export type StageStatus = "CONFIRMED" | "FAILED" | "UNKNOWN";
export type Certainty = "OBSERVED" | "INFERRED" | "OPERATOR" | "NOT_OBSERVED";

export type Evidence =
  | { code: "ADAPTER_UNREADABLE" | "ADAPTER_ABSENT" | "LINK_DOWN" | "LINK_UNKNOWN"; name: string }
  | { code: "NO_ADDRESS"; name: string }
  | { code: "LINK_UP"; name: string; speedBps: number | null }
  | { code: "OFF_SUBNET"; address: string; name: string }
  | { code: "NOT_PROBED"; address: string }
  | { code: "REPLIED"; address: string; rttMs: number; unixMicros: number }
  | { code: "ARP_ONLY" | "NO_REPLY"; address: string; unixMicros: number }
  | { code: "SEND_FAILED"; address: string; osError: number | null; unixMicros: number }
  | { code: "WAITING" | "UDP_NONE"; listenedMs: number }
  | { code: "UDP_RECEIVED" | "UDP_SILENT"; packets: number; ageMs: number }
  | { code: "VALID_D1"; packets: number; streams: number; ageMs: number }
  | { code: "D1_SILENT" | "D1_STOPPED"; ageMs: number }
  | { code: "NO_VALID_D1"; packets: number }
  | { code: "CHECKSUM_ERRORS"; count: number }
  | { code: "POINT_ELSEWHERE"; point: CapturePoint }
  | { code: "RELAYED_ON"; destination: string; sent: number }
  | { code: "OPERATOR_CONFIRMED" | "OPERATOR_DENIED"; unixMillis: number }
  | {
      code:
        | "NO_ADAPTER_CHOSEN"
        | "NO_TARGET"
        | "ANSWER_OUTDATED"
        | "ANSWER_BEFORE_LINK_LOSS"
        | "NO_CAPTURE"
        | "PERMISSION_DENIED"
        | "CAPTURE_FAILED"
        | "CAPTURE_HELD"
        | "CAPTURE_ENDED"
        | "UDP_NOT_CURRENT"
        | "MALFORMED_D1"
        | "NOT_D1"
        | "POINT_NOT_STATED"
        | "POINT_AT_RECEIVER"
        | "ARRIVED_AT_RECEIVER"
        | "ADDRESSED_ELSEWHERE"
        | "NOTHING_AT_RECEIVER"
        | "NO_VALID_D1_AT_RECEIVER"
        | "RECEIVER_NOT_SETTLED"
        | "OPERATOR_NOT_ASKED"
        | "HOST_IS_NOT_APPLICATION";
    };

export type NextStep =
  | "SETTLE_EARLIER_STAGE"
  | "CHOOSE_ADAPTER"
  | "CONNECT_ADAPTER"
  | "CHECK_CABLE"
  | "ENTER_TARGET"
  | "CHECK_IP_SETTINGS"
  | "PING_TARGET"
  | "LOOK_FOR_OTHER_EVIDENCE"
  | "START_CAPTURE"
  | "KEEP_WAITING"
  | "GRANT_CAPTURE_ACCESS"
  | "USE_DIRECT_UDP"
  | "CHECK_CAPTURE_ERROR"
  | "CHECK_SENDER_OUTPUT"
  | "SEND_TO_THIS_MAC"
  | "CHECK_FIREWALL"
  | "CHECK_PORT_FILTER"
  | "USE_MIRROR_OR_TAP"
  | "CHECK_PORT"
  | "CHECK_SENDER_FORMAT"
  | "INSPECT_PACKET"
  | "STATE_POINT"
  | "CAPTURE_AT_RECEIVER"
  | "CHECK_RECEIVER_ADDRESS"
  | "CHECK_RELAY"
  | "ASK_OPERATOR"
  | "CHECK_APPLICATION_PORT"
  | "CHECK_APPLICATION_CAMERA"
  | "CHECK_APPLICATION_COORDINATES";

export interface StageReport {
  stage: Stage;
  status: StageStatus;
  certainty: Certainty;
  /** Never empty. The decisive one is first. */
  evidence: Evidence[];
  /** In the order in which to try them. */
  next: NextStep[];
}

export interface Diagnosis {
  /** Always the six stages in their order. */
  stages: StageReport[];
  /** Where to continue. `null`: application confirmed and nothing failed. */
  focus: Stage | null;
}

/** Only for the samples. */
/** A diagnosis as it was saved, not judged again. From `read_diagnosis`. */
export interface SavedDiagnosis {
  file: string;
  schemaVersion: number;
  /** Version of the TRACE that saved it. */
  appVersion: string;
  timeUtc: string;
  unixMicros: number;
  observations: Observations;
  diagnosis: Diagnosis;
  /** `null` in a file of version 1, which had no event log. */
  events: EventLog | null;
}

// trace_core::events

export type PortOutcome = "OPEN" | "REFUSED" | "TIMED_OUT" | "UNREACHABLE" | "FAILED";

/** One change of a state that TRACE already knows. It says what changed, never why. */
export type TraceEvent =
  | { code: "CAPTURE_STARTED"; provider: SourceRequest["provider"]; interface: string | null }
  | { code: "CAPTURE_STOPPED" }
  | { code: "UDP_FIRST" }
  | { code: "VALID_D1" }
  | { code: "UDP_STOPPED" }
  | { code: "NO_VALID_D1" }
  /** The total of checksum errors of the capture so far. */
  | { code: "D1_ERRORS"; count: number }
  | { code: "ADAPTER_LOST"; name: string }
  | { code: "ADAPTER_BACK"; name: string }
  | { code: "CAPTURE_HELD" }
  | { code: "CAPTURE_RESUMED" }
  | { code: "PERMISSION_DENIED" }
  | { code: "CAPTURE_FAILED"; error: string }
  | { code: "START_REFUSED"; error: string }
  | { code: "PING_REPLIED"; address: string; rttMs: number }
  | { code: "PING_NO_REPLY"; address: string }
  | { code: "PING_SEND_FAILED"; address: string; osError: number | null }
  | { code: "TCP_PORT"; address: string; port: number; outcome: PortOutcome };

export interface LoggedEvent {
  unixMillis: number;
  event: TraceEvent;
}

export interface EventLog {
  /** Oldest first, at most 500. */
  entries: LoggedEvent[];
  /** Older events that did not fit. */
  dropped: number;
}

export interface DiagnosisCase {
  observations: Observations;
  diagnosis: Diagnosis;
}

// Updates, see src-tauri/src/update.rs.

export interface UpdateSettings {
  /** Checks at launch and once a day. On until the user turns it off. */
  autoCheck: boolean;
  /** Whether the user has seen the note that the app checks for updates. */
  introSeen: boolean;
}

export type UpdateCheck =
  | { state: "CURRENT"; current: string }
  | {
      state: "AVAILABLE";
      current: string;
      version: string;
      /** What changed, as written in the release. */
      notes: string | null;
      /** RFC 3339. */
      date: string | null;
    };

export interface UpdateProgress {
  received: number;
  /** `null` when the server does not say. */
  total: number | null;
}

/** Work that installing or restarting would end. */
export type UpdateActivity = "CAPTURE" | "RELAY" | "SIGNAL" | "CHANGE";

export type UpdateError =
  | { code: "OFFLINE"; detail: string }
  | { code: "SERVER"; detail: string }
  | { code: "BAD_SIGNATURE"; detail: string }
  | { code: "BUSY"; activity: UpdateActivity }
  | { code: "NOTHING_TO_INSTALL" }
  | { code: "ALREADY_RUNNING" }
  | { code: "INSTALL_FAILED"; detail: string }
  | { code: "SETTINGS_UNAVAILABLE"; detail: string };

// Settings screen, see src-tauri/src/settings.rs.

/** Read with access(2), which opens no device. */
export type CaptureAccess = "GRANTED" | "DENIED" | "UNKNOWN";

export interface SettingsInfo {
  dataFolder: string;
  recordingsFolder: string;
  /** Made by the first saved file. */
  recordingsFolderExists: boolean;
  /** As macOS describes itself. */
  osVersion: string;
  passiveCapture: CaptureAccess;
}
