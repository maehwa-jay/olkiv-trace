import { useCapture } from "../lib/capture";
import type { RelayStatus } from "../lib/contracts";
import { relayStopText } from "../lib/errors";
import { isTestStream, useGenerator } from "../lib/generator";
import { t } from "../lib/i18n";
import { relayFinding, useLive } from "../lib/live";
import type { Live, LiveState } from "../lib/live";
import { cameraLabel, clockTime, count } from "../lib/packets";
import { useRelayStatus } from "../lib/relay";
import { Pose } from "./Pose";

const NONE = "—";
const tone: Record<LiveState, string> = {
  OFF: "neutral",
  HELD: "warn",
  NO_UPDATES: "warn",
  WAITING: "neutral",
  UDP_STOPPED: "bad",
  NO_VALID_D1: "warn",
  VALID_D1: "ok",
};

export function LivePill({ state }: { state: LiveState }) {
  return (
    <span className={`pill ${tone[state]}`} data-testid="live-state" data-state={state}>
      <i className="dot" /> {t(`live.${state}`)}
    </span>
  );
}

/** The present position of one camera, and what was received and handed on. */
export function LiveInspector() {
  const live = useLive();
  const idle = useCapture((state) => state.run === null);
  const paused = useCapture((state) => state.paused !== null);
  const relay = useRelayStatus();
  const runs = useGenerator((state) => state.runs);
  const test = live.stream !== null && isTestStream(runs, live.stream.key.src);
  return (
    <>
      <div className="inspect-section" data-testid="live-pose">
        <div className="row">
          <h3>{t("live.position")}</h3>
          <span className="tiny">
            {live.stream ? cameraLabel(live.stream.key.cameraId) : NONE}
          </span>
        </div>
        <LivePill state={live.state} />
        <Pose frame={live.pose} />
        {test && (
          <p className="tiny warn" data-testid="live-test-signal">
            {t("testSignal.stream")}
          </p>
        )}
        <p className="tiny" data-testid="live-note">
          {idle ? t("live.note.IDLE") : liveNote(live)} {paused && t("live.pausedNote")}
        </p>
      </div>
      {!idle && (
        <>
          <div className="inspect-section">
            <h3>{t("live.received")}</h3>
            <ReceptionCounters live={live} />
          </div>
          <div className="inspect-section">
            <h3>{t("relay.title")}</h3>
            <p
              className={`tiny ${relay?.state === "RUNNING" ? "warn" : ""}`}
              data-testid="relay-state"
            >
              {relay ? relayText(relay) : t("live.receiveOnly")}
            </p>
            {relay && <RelayCounters relay={relay} />}
          </div>
        </>
      )}
    </>
  );
}

const relayText = (relay: RelayStatus): string =>
  relay.state === "RUNNING"
    ? t("live.relayOn", { destination: relay.path.destination })
    : relayStopText(relay.reason);

function liveNote({ state, pose }: Live): string {
  // Other cameras are live, but not the one that is shown.
  if (state === "VALID_D1" && !pose) return t("live.note.CAMERA_SILENT");
  return t(`live.note.${state}`);
}

/** Everything that the capture received, apart from what the relay did with it. */
export function ReceptionCounters({ live: { state, stream } }: { live: Live }) {
  const latest = useCapture(({ live }) => live.latest);
  const stats = latest?.stats;
  const reception = latest?.metrics.reception;
  const number = (value: number | undefined) => (value === undefined ? NONE : count(value));
  const measuring = state !== "OFF" && state !== "HELD" && state !== "NO_UPDATES";
  const pps = measuring ? stream?.pps : null;
  const rows = [
    ["rx", number(stats?.receivedPackets), false],
    ["valid", number(reception?.validPackets), false],
    ["checksum", number(reception?.checksumErrors), !!reception?.checksumErrors],
    ["other", number(reception?.otherPackets), false],
    ["queueDrops", number(stats?.queueDrops), !!stats?.queueDrops],
    ["rate", pps == null ? NONE : `${pps.toFixed(2)} Hz`, false],
    [
      "last",
      stats?.lastReceivedUnixMicros == null ? NONE : clockTime(stats.lastReceivedUnixMicros),
      false,
    ],
  ] as const;
  return (
    <dl className="kv" data-testid="reception">
      {rows.map(([name, value, warn]) => (
        <div key={name} title={name === "other" ? t("live.count.otherNote") : undefined}>
          <dt>
            {t(`live.count.${name}`)}
            {name === "rate" && stream && ` · ${cameraLabel(stream.key.cameraId)}`}
          </dt>
          <dd className={warn ? "warn" : ""}>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** What this Mac did with the datagrams. It cannot tell what the destination did. */
export function RelayCounters({ relay }: { relay: RelayStatus }) {
  const rows = [
    ["sent", relay.sent, false],
    ["sendErrors", relay.sendErrors, true],
    ["filtered", relay.filtered, false],
    ["queueDrops", relay.queueDrops, true],
  ] as const;
  const finding = relayFinding(relay);
  return (
    <>
      <dl className="kv" data-testid="relay-counters">
        {rows.map(([name, value, bad]) => (
          <div key={name}>
            <dt>{t(`relay.count.${name}`)}</dt>
            <dd className={bad && value > 0 ? "warn" : ""}>
              {count(value)}
              {name === "sendErrors" && relay.lastSendError !== null && (
                <span className="tiny"> · {t("relay.lastError", { os: relay.lastSendError })}</span>
              )}
            </dd>
          </div>
        ))}
      </dl>
      {finding && (
        <p className="tiny warn" data-testid="relay-finding">
          {t(`live.relay.${finding}`, { sender: relay.path.sender })}
        </p>
      )}
      <p className="tiny">{t("relay.receiptNote")}</p>
    </>
  );
}
