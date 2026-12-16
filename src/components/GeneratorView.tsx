import { adapterLabel } from "../lib/adapters";
import { findAdapter, useCapture } from "../lib/capture";
import type { D1Values, GeneratorStatus, TestSignal } from "../lib/contracts";
import { generatorErrorText, generatorStopText } from "../lib/errors";
import {
  LOOPBACK,
  camerasInUse,
  patternKinds,
  sendingAddresses,
  signalAxes,
  signalFields,
  useGenerator,
  useRelayBlocks,
} from "../lib/generator";
import type { GeneratorDraft, NumberField, PendingSignal } from "../lib/generator";
import { t } from "../lib/i18n";
import { cameraLabel, count, duration } from "../lib/packets";
import { useSecondsLeft } from "./ChangePanel";
import { NicsNotice } from "./Notices";

/** One step at a time: settings, confirmation, running signal. It is off until then. */
export function GeneratorView() {
  const { pending, status, error } = useGenerator();
  const running = status?.state === "RUNNING";
  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("generator.eyebrow")}</div>
          <h1>{t("generator.title")}</h1>
          <div className="description">{t("generator.description")}</div>
        </div>
      </div>
      <NicsNotice />
      <section className="tablepanel">
        <div className="panelbody generator">
          {error && (
            <div className="notice bad" role="alert">
              {generatorErrorText(error)}
            </div>
          )}
          {running ? (
            <Running status={status} />
          ) : pending ? (
            <Plan key={pending.plan.token} pending={pending} />
          ) : (
            <>
              {status && <Ended status={status} />}
              <SignalForm />
            </>
          )}
        </div>
      </section>
    </>
  );
}

function SignalForm() {
  const { draft, busy, edit, plan } = useGenerator();
  const nics = useCapture((state) => state.nics);
  const blocked = useRelayBlocks();
  const addresses = sendingAddresses(nics);
  const listed =
    draft.source === "" ||
    draft.source === LOOPBACK ||
    addresses.some(({ address }) => address === draft.source);

  return (
    <form
      aria-label={t("generator.form")}
      onSubmit={(event) => {
        event.preventDefault();
        void plan();
      }}
    >
      {blocked && <div className="notice warn">{t("generatorError.RELAY_RUNNING")}</div>}
      <fieldset className="settings" disabled={busy !== null}>
        <h3>{t("generator.path")}</h3>
        <div className="fields path">
          <label>
            {t("generator.source")}
            <select
              className="control"
              value={draft.source}
              onChange={(event) => edit({ source: event.target.value })}
            >
              <option value="">{t("generator.chooseSource")}</option>
              {addresses.map(({ adapter, address }) => (
                <option key={`${adapter.bsdName} ${address}`} value={address}>
                  {address} · {adapterLabel(adapter)}
                </option>
              ))}
              <option value={LOOPBACK}>{t("generator.loopback", { address: LOOPBACK })}</option>
              {!listed && (
                <option value={draft.source}>
                  {t("generator.absent", { address: draft.source })}
                </option>
              )}
            </select>
          </label>
          <label>
            {t("generator.destination")}
            <input
              className="control mono"
              placeholder={t("relay.addressPlaceholder")}
              spellCheck={false}
              value={draft.destination}
              onChange={(event) => edit({ destination: event.target.value })}
            />
          </label>
          <NumberInput field="PORT" placeholder={t("toolbar.portPlaceholder")} />
        </div>
        <h3>{t("generator.values")}</h3>
        <div className="fields values">
          {signalFields.map((field) => (
            <NumberInput key={field} field={field} />
          ))}
        </div>
        <h3>{t("generator.pattern")}</h3>
        <div className="fields pattern">
          <label>
            {t("generator.kind")}
            <select
              className="control"
              value={draft.pattern}
              onChange={(event) =>
                edit({ pattern: event.target.value as GeneratorDraft["pattern"] })
              }
            >
              {patternKinds.map((kind) => (
                <option key={kind} value={kind}>
                  {t(`generator.kind.${kind}`)}
                </option>
              ))}
            </select>
          </label>
          {draft.pattern === "AXIS" && (
            <label>
              {t("generator.axis")}
              <select
                className="control"
                value={draft.axis}
                onChange={(event) => edit({ axis: event.target.value as GeneratorDraft["axis"] })}
              >
                {signalAxes.map((axis) => (
                  <option key={axis} value={axis}>
                    {t(`signal.${axis}`)}
                  </option>
                ))}
              </select>
            </label>
          )}
          {draft.pattern !== "FIXED" && (
            <>
              <NumberInput field="TRAVEL" />
              <NumberInput field="PERIOD" />
            </>
          )}
          <NumberInput field="RATE" />
          <NumberInput field="SECONDS" />
        </div>
      </fieldset>
      <p className="tiny">{t("generator.offNote")}</p>
      <p className="tiny">{t("generator.markNote")}</p>
      <div className="actions">
        <button type="submit" className="toolbtn primary" disabled={busy !== null || blocked}>
          {t("generator.check")}
        </button>
      </div>
    </form>
  );
}

function NumberInput({ field, placeholder }: { field: NumberField; placeholder?: string }) {
  const value = useGenerator((state) => state.draft.numbers[field]);
  const editNumber = useGenerator((state) => state.editNumber);
  return (
    <label>
      {t(`signal.${field}`)}
      <input
        className="control mono"
        placeholder={placeholder}
        spellCheck={false}
        value={value}
        onChange={(event) => editNumber(field, event.target.value)}
      />
    </label>
  );
}

type Row = readonly [name: string, value: string];

function Rows({ rows, testId }: { rows: Row[]; testId: string }) {
  return (
    <dl className="kv" data-testid={testId}>
      {rows.map(([name, value]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function usePathRows({ path, sourcePort }: { path: GeneratorStatus["path"]; sourcePort?: number }) {
  const nics = useCapture((state) => state.nics);
  const adapter = findAdapter(nics, path.interface);
  const source = sourcePort === undefined ? path.source : `${path.source}:${sourcePort}`;
  return [
    [t("generator.destination"), path.destination],
    [t("generator.source"), source],
    [t("approval.adapter"), adapter ? adapterLabel(adapter) : path.interface],
  ] as const;
}

const valueNames = {
  PAN: "panDeg",
  TILT: "tiltDeg",
  ROLL: "rollDeg",
  X: "xMm",
  Y: "yMm",
  Z: "zMm",
  ZOOM: "zoomRaw",
  FOCUS: "focusRaw",
} as const satisfies Record<string, keyof D1Values>;

function signalRows({ values, pattern, rate, seconds, packets }: TestSignal): Row[] {
  const travel =
    pattern.kind === "FIXED"
      ? t("generator.kind.FIXED")
      : t("generator.moves", {
          what:
            pattern.kind === "AXIS" ? t(`signal.${pattern.axis}`) : t("generator.kind.ZOOM_FOCUS"),
          travel: pattern.travel,
          seconds: pattern.periodSeconds,
        });
  return [
    [t("signal.CAMERA_ID"), String(values.cameraId)],
    ...Object.entries(valueNames).map(
      ([field, name]) =>
        [t(`signal.${field as keyof typeof valueNames}`), String(values[name])] as const,
    ),
    [t("generator.pattern"), travel],
    [t("signal.RATE"), String(rate)],
    [t("signal.SECONDS"), t("generator.planned", { seconds, count: count(packets) })],
  ];
}

function Plan({ pending }: { pending: PendingSignal }) {
  const { start, discard, confirm, confirmed, busy, runs } = useGenerator();
  const { plan, expiresAt } = pending;
  const seconds = useSecondsLeft(expiresAt);
  const { run, live } = useCapture();
  const { cameraId } = plan.signal.values;
  const inUse = camerasInUse(run, live.latest, runs, cameraId);
  return (
    <div className="approval" role="group" aria-label={t("generator.confirm")}>
      <strong>{t("generator.confirm")}</strong>
      <div className="change-plan">
        <div>
          <Rows rows={[...usePathRows(plan)]} testId="signal-path" />
          {inUse.length > 0 && (
            <div className="notice bad" data-testid="camera-in-use">
              {t("generator.cameraInUse", {
                camera: cameraLabel(cameraId),
                sources: inUse.join(", "),
              })}
            </div>
          )}
          <ul className="change-warnings" data-testid="warnings">
            <li>{t("generator.warning.control")}</li>
            <li>{t("generator.warning.mark")}</li>
            <li>{t("generator.warning.receipt")}</li>
            <li>{t("generator.warning.ends")}</li>
          </ul>
        </div>
        <Rows rows={signalRows(plan.signal)} testId="signal-values" />
      </div>
      <div className="actions pinned">
        <label className="check route-approval">
          <input
            type="checkbox"
            checked={confirmed}
            onChange={(event) => confirm(event.target.checked)}
          />
          {t("generator.statement", { destination: plan.path.destination })}
        </label>
        <button
          type="button"
          className="toolbtn primary"
          disabled={!confirmed || seconds === 0 || busy !== null}
          onClick={() => void start()}
        >
          {t("generator.start", { destination: plan.path.destination })}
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

/** What this Mac did. It cannot tell what the destination received. */
function Counters({ status }: { status: GeneratorStatus }) {
  const { sent, sendErrors, skipped, signal } = status;
  const rows = [
    ["sent", t("generator.sentOf", { count: count(sent), total: count(signal.packets) }), false],
    ["sendErrors", count(sendErrors), sendErrors > 0],
    ["skipped", count(skipped), skipped > 0],
  ] as const;
  return (
    <>
      <dl className="kv" data-testid="signal-counters">
        {rows.map(([name, value, warn]) => (
          <div key={name}>
            <dt>{t(`generator.count.${name}`)}</dt>
            <dd className={warn ? "warn" : ""}>{value}</dd>
          </div>
        ))}
      </dl>
      <p className="tiny">{t("generator.receiptNote")}</p>
    </>
  );
}

function Running({ status }: { status: GeneratorStatus }) {
  const { stop, busy } = useGenerator();
  const endsAt = status.startedUnixMicros / 1000 + status.signal.seconds * 1000;
  const seconds = useSecondsLeft(endsAt);
  return (
    <div className="approval" role="group" aria-label={t("generator.sending")}>
      <strong>{t("generator.sending")}</strong>
      <div className="change-plan">
        <div>
          <Rows rows={[...usePathRows(status)]} testId="signal-path" />
          <Counters status={status} />
          <p className="tiny" data-testid="signal-left">
            {t("generator.left", { time: duration(seconds * 1000) })}
          </p>
        </div>
        <Rows rows={signalRows(status.signal)} testId="signal-values" />
      </div>
      <div className="actions pinned">
        <button
          type="button"
          className="toolbtn primary running"
          disabled={busy !== null}
          onClick={() => void stop()}
        >
          {t("generator.stopHere")}
        </button>
      </div>
    </div>
  );
}

function Ended({ status }: { status: GeneratorStatus }) {
  if (status.state !== "STOPPED") return null;
  const asked = status.reason.code === "REQUESTED" || status.reason.code === "COMPLETED";
  return (
    <section className="signal-ended" aria-label={t("generator.last")}>
      <div className={`notice ${asked ? "" : "warn"}`} data-testid="signal-ended">
        {generatorStopText(status.reason)}
      </div>
      <Counters status={status} />
    </section>
  );
}
