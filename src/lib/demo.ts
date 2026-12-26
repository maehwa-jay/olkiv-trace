// The native side of Demo mode. Every value here is invented, stays in this page and never
// reaches Rust, a file or the network. `api.ts` uses it only while `isDemo` is set.

import type {
  Adapter,
  CaptureBatch,
  CaptureRequest,
  ChangeState,
  D1Frame,
  Neighbor,
  NicInventory,
  ObservedPacket,
  ProfileList,
  RecordingList,
  RouteEntry,
  SecondaryOverview,
  SessionStats,
  SnapshotList,
  StreamSnapshot,
  UpdateSettings,
} from "./contracts";

/** Demo has no such function, because it would touch a file, this Mac or the network. */
export interface DemoError {
  code: "NOT_IN_DEMO";
}
const notInDemo: DemoError = { code: "NOT_IN_DEMO" };

/** Read-only or without a state of its own, so Demo may ask the real native side. */
const passedOn = ["app_info", "diagnose"];

/** Also the capture point of every simulated packet. */
export const DEMO_POINT = "demo";
const SESSION_ID = 1;
const BATCH_MS = 100;
const WINDOW_MS = 2000;
const PACKETS_PER_BATCH = 6;
const PPS = (PACKETS_PER_BATCH * 1000) / BATCH_MS;

// Addresses reserved for documentation (RFC 5737).
const LISTENER = "192.0.2.10";
const cameras = [
  { id: 1, src: "192.0.2.21:50001" },
  { id: 2, src: "192.0.2.22:50002" },
];

const adapter: Adapter = {
  bsdName: "demo0",
  present: true,
  hardwareName: "Simulated Ethernet",
  kind: "VIRTUAL",
  mac: "02:00:00:00:00:01",
  hardwareMac: "02:00:00:00:00:01",
  link: "UP",
  speedBps: 1_000_000_000,
  ipv4: [{ address: LISTENER, prefix: 24 }],
  gateway: null,
  defaultRoute: false,
  fingerprint: "demo/02:00:00:00:00:01",
  services: [],
};

/** The 29 bytes of MASTER_PROMPT section 4, with the frame that they hold. */
export function simulatedD1(cameraId: number, second: number): { hex: string; frame: D1Frame } {
  const turn = second * 0.8 + cameraId;
  const signed = [
    Math.round(30 * Math.sin(turn) * 32768),
    Math.round(10 * Math.sin(turn / 2) * 32768),
    0,
    Math.round(1500 * Math.cos(turn) * 64),
    Math.round(800 * Math.sin(turn) * 64),
    1600 * 64,
  ];
  const [pan, tilt, roll, x, y, z] = signed as [number, number, number, number, number, number];
  const zoomRaw = 2048 + cameraId;
  const focusRaw = 4096;
  const bytes = [0xd1, cameraId];
  for (const value of [...signed, zoomRaw, focusRaw]) {
    bytes.push((value >> 16) & 0xff, (value >> 8) & 0xff, value & 0xff);
  }
  bytes.push(0, 0);
  const checksum = (0x40 - bytes.reduce((sum, byte) => sum + byte, 0)) & 0xff;
  bytes.push(checksum);
  return {
    hex: bytes.map((byte) => byte.toString(16).padStart(2, "0").toUpperCase()).join(""),
    frame: {
      cameraId,
      panDeg: pan / 32768,
      tiltDeg: tilt / 32768,
      rollDeg: roll / 32768,
      xMm: x / 64,
      yMm: y / 64,
      zMm: z / 64,
      zoomRaw,
      focusRaw,
      spare: [0, 0],
      checksum,
    },
  };
}

/** One simulated capture. Ends with `stop`. */
class Simulation {
  private readonly began = Date.now();
  private readonly timer = window.setInterval(() => this.deliver(false), BATCH_MS);
  private batch = 0;
  private received = 0;
  private lastMicros: number | null = null;

  constructor(
    private readonly request: CaptureRequest,
    private readonly send: (batch: CaptureBatch) => void,
  ) {}

  stop(): SessionStats {
    window.clearInterval(this.timer);
    this.deliver(true);
    return this.stats(true);
  }

  private stats(last: boolean): SessionStats {
    return {
      state: last ? "STOPPED" : "RUNNING",
      sessionId: SESSION_ID,
      receivedPackets: this.received,
      receivedBytes: this.received * 29,
      lastReceivedUnixMicros: this.lastMicros,
      queueDrops: 0,
      kernelDrops: null,
      skippedFrames: null,
    };
  }

  private deliver(last: boolean): void {
    const from = this.batch * BATCH_MS;
    this.batch += 1;
    const { source, expectedRate } = this.request;
    const port = source.provider === "DIRECT_UDP" ? source.port : 1;
    const dst = { address: LISTENER, port };
    const packets: ObservedPacket[] = [];
    for (let index = 0; !last && index < PACKETS_PER_BATCH; index++) {
      const atMs = from + ((index + 1) * BATCH_MS) / PACKETS_PER_BATCH;
      for (const { id, src } of cameras) {
        const { hex, frame } = simulatedD1(id, atMs / 1000);
        this.received += 1;
        this.lastMicros = Math.round((this.began + atMs) * 1000);
        packets.push({
          seq: this.received,
          atMs,
          unixMicros: this.lastMicros,
          flow: { capturePoint: DEMO_POINT, src, dst },
          payloadHex: hex,
          d1: frame,
          d1Error: null,
        });
      }
    }
    const perCamera = this.received / cameras.length;
    const streams = cameras.map(({ id, src }): StreamSnapshot => {
      const pose = simulatedD1(id, (last ? from : from + BATCH_MS) / 1000).frame;
      return {
        key: { capturePoint: DEMO_POINT, src, dst, cameraId: id },
        activity: "ACTIVE",
        movement: "MOVING",
        validPackets: perCamera,
        checksumErrors: 0,
        recoveries: 0,
        lastSeenAgeMs: 0,
        windowMs: WINDOW_MS,
        pps: PPS,
        interarrivalJitterMs: 0,
        gapEstimate: expectedRate === null ? null : { longIntervals: 0, unfilledSlots: 0 },
        pose,
      };
    });
    const some = this.received > 0;
    this.send({
      batch: this.batch,
      last,
      elapsedMs: last ? from : from + BATCH_MS,
      source: { linkType: null, snaplen: null, clock: "APP" },
      packets,
      omittedPackets: 0,
      gaps: [],
      recording: null,
      relay: null,
      stats: this.stats(last),
      metrics: {
        reception: {
          signal: some ? "VALID_D1" : "WAITING",
          lastPacketAgeMs: some ? 0 : null,
          validPackets: this.received,
          checksumErrors: 0,
          otherPackets: 0,
        },
        streams: some ? streams : [],
        unattributedChecksumErrors: 0,
        evictedStreams: 0,
        untrackedPackets: 0,
      },
    });
  }
}

let simulation: Simulation | null = null;

/** Answers like Rust, or with `passOn` for the two commands that Demo may forward. */
export async function demoInvoke(
  command: string,
  passOn: () => Promise<unknown>,
): Promise<unknown> {
  if (passedOn.includes(command)) return passOn();
  switch (command) {
    case "list_nics":
      return { adapters: [adapter] } satisfies NicInventory;
    case "read_routes":
      return [
        {
          destination: "192.0.2.0",
          prefix: 24,
          nextHop: { kind: "DIRECT" },
          interface: "demo0",
          scoped: false,
          cloned: false,
        },
      ] satisfies RouteEntry[];
    case "read_neighbors":
      return cameras.map(
        ({ id, src }): Neighbor => ({
          address: src.split(":")[0]!,
          interface: "demo0",
          mac: `02:00:00:00:01:0${id}`,
          state: "LEARNED",
          group: false,
        }),
      );
    case "stop_capture": {
      const stats = simulation?.stop() ?? null;
      simulation = null;
      if (stats) return stats;
      throw { code: "SESSION_NOT_FOUND", sessionId: SESSION_ID };
    }
    case "list_profiles":
      return { profiles: [], damagedFile: null } satisfies ProfileList;
    case "list_snapshots":
      return { snapshots: [], limit: 50, damagedFile: null } satisfies SnapshotList;
    case "list_recordings":
      return { folder: "—", files: [] } satisfies RecordingList;
    case "change_state":
      return { recovery: null, lastChange: null, damagedRecord: null } satisfies ChangeState;
    case "secondary_state":
      return {
        record: null,
        ownership: null,
        damagedRecord: null,
        writeVerified: false,
      } satisfies SecondaryOverview;
    case "scan_report":
      return null;
    // Demo mode reaches no server, so it never checks for updates and has nothing to say
    // about them. The other update commands are refused.
    case "update_settings":
      return { autoCheck: false, introSeen: true } satisfies UpdateSettings;
    default:
      throw notInDemo;
  }
}

/** Nothing is received on the port. The packets are made here. */
export function startDemoCapture(
  request: CaptureRequest,
  onBatch: (batch: CaptureBatch) => void,
): number {
  simulation?.stop();
  simulation = new Simulation(request, onBatch);
  return SESSION_ID;
}
