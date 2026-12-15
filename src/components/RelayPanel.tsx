import { adapterLabel } from "../lib/adapters";
import { findAdapter, useCapture } from "../lib/capture";
import type { RelayPath, RelayStatus } from "../lib/contracts";
import { relayErrorText, relayStopText } from "../lib/errors";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";
import {
  WEB_MANAGEMENT_PORT,
  relayObstacle,
  useRelay,
  useRelayStatus,
} from "../lib/relay";
import type { PendingRelay } from "../lib/relay";
import { useSecondsLeft } from "./ChangePanel";

/** One step at a time: addresses, confirmation, running relay. It is off until then. */
export function RelayPanel() {
  const { pending, error } = useRelay();
  const status = useRelayStatus();
  const running = status?.state === "RUNNING";
  return (
    <div className="panelbody" role="tabpanel" aria-label={t("relay.title")}>
      {error && (
        <div className="notice bad" role="alert">
          {relayErrorText(error)}
        </div>
      )}
      {running ? (
        <Running status={status} />
      ) : pending ? (
        <Plan key={pending.plan.token} pending={pending} />
      ) : (
        <>
          <RelayForm />
          {status && <Ended status={status} />}
        </>
      )}
    </div>
  );
}

function RelayForm() {
  const { draft, example, busy, edit, loadExample, plan } = useRelay();
  const run = useCapture((state) => state.run);
  const listen = useCapture((state) => state.draft);
  const obstacle = relayObstacle(run);
  const source = run && run.phase !== "ENDED" ? run.request.source : null;
  const receiving = source?.provider === "DIRECT_UDP" ? source : null;
  const ports = [String(receiving?.port ?? listen.port), draft.destinationPort];
  const webPort = ports.some((port) => port.trim() === String(WEB_MANAGEMENT_PORT));

  const field = (name: keyof typeof draft, placeholder: string) => (
    <label>
      {t(`relay.${name}`)}
      <input
        className="control mono"
        placeholder={placeholder}
        spellCheck={false}
        inputMode={name === "destinationPort" ? "numeric" : undefined}
        value={draft[name]}
        onChange={(event) => edit({ [name]: event.target.value })}
      />
    </label>
  );
  const address = t("relay.addressPlaceholder");
  return (
    <form
      aria-label={t("relay.form")}
      onSubmit={(event) => {
        event.preventDefault();
        void plan();
      }}
    >
      <div className={`notice ${obstacle ? "warn" : ""}`} data-testid="relay-source">
        {obstacle
          ? t(`relay.obstacle.${obstacle}`)
          : t("relay.receiving", { address: `${receiving?.address}:${receiving?.port}` })}
      </div>
      <fieldset className="settings" disabled={busy !== null}>
        <div className="fields relay-fields">
          {field("sender", address)}
          {field("source", address)}
          {field("destination", address)}
          {field("destinationPort", t("toolbar.portPlaceholder"))}
        </div>
      </fieldset>
      {webPort && (
        <p className="tiny warn" data-testid="web-port">
          {t("relay.webPort", { port: WEB_MANAGEMENT_PORT })}
        </p>
      )}
      <p className="tiny">{t("relay.offNote")}</p>
      {example && (
        <ul className="change-warnings" data-testid="relay-example">
          <li>{t("relay.example.unconfirmed")}</li>
          <li>{t("relay.example.ownAddresses")}</li>
          <li>{t("relay.example.duplicate")}</li>
          <li>{t("relay.example.webPort", { port: WEB_MANAGEMENT_PORT })}</li>
        </ul>
      )}
      <div className="actions">
        <button
          type="submit"
          className="toolbtn primary"
          disabled={busy !== null || obstacle !== null}
        >
          {t("relay.check")}
        </button>
        <button type="button" className="toolbtn" disabled={busy !== null} onClick={loadExample}>
          {t("relay.loadExample")}
        </button>
      </div>
    </form>
  );
}

function Path({ path, sourcePort }: { path: RelayPath; sourcePort?: number }) {
  const nics = useCapture((state) => state.nics);
  const label = (name: string) => {
    const adapter = findAdapter(nics, name);
    return adapter ? adapterLabel(adapter) : name;
  };
  const rows = [
    ["sender", path.sender, ""],
    ["listen", path.listen, label(path.receiveInterface)],
    [
      "source",
      sourcePort === undefined ? path.source : `${path.source}:${sourcePort}`,
      label(path.interface),
    ],
    ["destination", path.destination, ""],
  ] as const;
  return (
    <dl className="kv" data-testid="relay-path">
      {rows.map(([name, address, adapter]) => (
        <div key={name}>
          <dt>{t(`relay.${name}`)}</dt>
          <dd>
            {address}
            {adapter && <span className="tiny"> · {adapter}</span>}
          </dd>
        </div>
      ))}
    </dl>
  );
}

function Plan({ pending }: { pending: PendingRelay }) {
  const { start, discard, busy } = useRelay();
  const { plan, expiresAt } = pending;
  const seconds = useSecondsLeft(expiresAt);
  return (
    <div className="approval" role="group" aria-label={t("relay.confirm")}>
      <strong>{t("relay.confirm")}</strong>
      <div className="change-plan">
        <Path path={plan.path} />
        <ul className="change-warnings" data-testid="warnings">
          <li>{t("relay.warning.destination")}</li>
          <li>{t("relay.warning.unchanged")}</li>
          <li>{t("relay.warning.receipt")}</li>
          <li>{t("relay.warning.loop")}</li>
          <li>{t("relay.warning.ends")}</li>
        </ul>
      </div>
      <div className="actions pinned">
        <button
          type="button"
          className="toolbtn primary"
          disabled={seconds === 0 || busy !== null}
          onClick={() => void start()}
        >
          {t("relay.start", { destination: plan.path.destination })}
        </button>
        <button type="button" className="toolbtn" onClick={discard}>
          {t("approval.discard")}
        </button>
        <span className={`tiny ${seconds === 0 ? "warn" : ""}`}>
          {seconds === 0 ? t("approval.expired") : t("approval.expires", { seconds })}
        </span>
      </div>
    </div>
  );
}

function Counters({ status }: { status: RelayStatus }) {
  const rows = [
    ["sent", status.sent, false],
    ["sendErrors", status.sendErrors, true],
    ["filtered", status.filtered, false],
    ["queueDrops", status.queueDrops, true],
  ] as const;
  return (
    <>
      <dl className="kv" data-testid="relay-counters">
        {rows.map(([name, value, bad]) => (
          <div key={name}>
            <dt>{t(`relay.count.${name}`)}</dt>
            <dd className={bad && value > 0 ? "warn" : ""}>
              {count(value)}
              {name === "sendErrors" && status.lastSendError !== null && (
                <span className="tiny">
                  {" "}
                  · {t("relay.lastError", { os: status.lastSendError })}
                </span>
              )}
            </dd>
          </div>
        ))}
      </dl>
      <p className="tiny">{t("relay.receiptNote")}</p>
    </>
  );
}

function Running({ status }: { status: RelayStatus }) {
  const { stop, busy } = useRelay();
  return (
    <div className="approval" role="group" aria-label={t("relay.running")}>
      <strong>{t("relay.running")}</strong>
      <div className="change-plan">
        <Path path={status.path} sourcePort={status.sourcePort} />
        <div>
          <Counters status={status} />
        </div>
      </div>
      <div className="actions">
        <button
          type="button"
          className="toolbtn primary running"
          disabled={busy !== null}
          onClick={() => void stop()}
        >
          {t("relay.stop")}
        </button>
      </div>
    </div>
  );
}

function Ended({ status }: { status: RelayStatus }) {
  if (status.state !== "STOPPED") return null;
  const asked = status.reason.code === "REQUESTED" || status.reason.code === "CAPTURE_ENDED";
  return (
    <section className="relay-ended" aria-label={t("relay.last")}>
      <div className={`notice ${asked ? "" : "warn"}`} role="status">
        {relayStopText(status.reason)}
      </div>
      <Counters status={status} />
    </section>
  );
}
