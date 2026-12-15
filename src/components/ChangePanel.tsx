import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { adapterLabel, maskOf } from "../lib/adapters";
import { useCapture, usesAdapter } from "../lib/capture";
import { useChange } from "../lib/change";
import type { PendingPlan } from "../lib/change";
import type {
  AdapterIdentity,
  ChangePlan,
  ChangeReport,
  ChangeWarning,
  Ipv4Assignment,
  Ipv4Settings,
  RecoveryOffer,
} from "../lib/contracts";
import { changeErrorText, failureText, storageText } from "../lib/errors";
import { t } from "../lib/i18n";
import { findById, useNetwork } from "../lib/network";
import { GapNotice } from "./Notices";

/** One step at a time: settings, plan, change, result. Only the plan can be applied. */
export function ChangePanel() {
  const { pending, busy, result, state, error, refresh } = useChange();
  useEffect(() => {
    void refresh();
  }, [refresh]);

  let step: ReactNode;
  if (busy === "APPLYING") {
    step = (
      <div className="notice warn" role="status">
        {t("change.applying")}
      </div>
    );
  } else if (pending) step = <Plan key={pending.plan.token} pending={pending} />;
  else if (result) step = <Result {...result} />;
  else if (state?.recovery) step = <Recovery offer={state.recovery} />;
  else step = <Settings />;

  return (
    <div className="panelbody" role="tabpanel" aria-label={t("change.title")}>
      {state?.damagedRecord && (
        <div className="notice warn">{t("change.damaged", { path: state.damagedRecord })}</div>
      )}
      {error && (
        <div className="notice bad" role="alert">
          {changeErrorText(error)}
        </div>
      )}
      {step}
    </div>
  );
}

function Settings() {
  const { draft, busy, edit, plan } = useChange();
  const selected = useNetwork((state) => state.selected);
  const nics = useCapture((state) => state.nics);
  const adapter = findById(nics?.adapters, selected);
  if (!adapter?.present || adapter.kind !== "ETHERNET") {
    const reason = !selected
      ? "change.choose"
      : !adapter?.present
        ? "discovery.absent"
        : (`lock.${adapter.kind}` as const);
    return <div className="empty">{t(reason)}</div>;
  }
  const fixed = draft.method === "STATIC";
  return (
    <form
      aria-label={t("change.form")}
      onSubmit={(event) => {
        event.preventDefault();
        void plan();
      }}
    >
      <div className="tiny">{t("change.for", { adapter: adapterLabel(adapter) })}</div>
      <fieldset className="settings" disabled={busy !== null}>
        <div className="fields change-fields">
          <label>
            {t("adapter.method")}
            <select
              className="control"
              value={draft.method}
              onChange={({ target: { value } }) => edit({ method: value as typeof draft.method })}
            >
              <option value="STATIC">{t("method.STATIC")}</option>
              <option value="DHCP">{t("method.DHCP")}</option>
            </select>
          </label>
          {fixed && (
            <>
              <label>
                {t("adapter.ipv4")}
                <input
                  className="control mono"
                  placeholder={t("profiles.ipv4Placeholder")}
                  spellCheck={false}
                  value={draft.address}
                  onChange={(event) => edit({ address: event.target.value })}
                />
              </label>
              <label>
                {t("change.router")}
                <input
                  className="control mono"
                  placeholder={t("change.routerPlaceholder")}
                  spellCheck={false}
                  value={draft.router}
                  onChange={(event) => edit({ router: event.target.value })}
                />
              </label>
            </>
          )}
        </div>
      </fieldset>
      <p className="tiny">{t("change.note")}</p>
      <div className="actions">
        <button type="submit" className="toolbtn primary" disabled={busy !== null}>
          {t("change.check")}
        </button>
      </div>
    </form>
  );
}

export const assignedText = ({ address, prefix }: Ipv4Assignment) => `${address}/${prefix ?? "?"}`;

/** The rows of System Settings. `null` settings are ones TRACE cannot express. */
function rows(settings: Ipv4Settings | null) {
  if (!settings) return { method: t("method.OTHER"), address: "—", mask: "—", router: "—" };
  if (settings.method === "DHCP") {
    const server = t("change.byServer");
    return { method: t("method.DHCP"), address: server, mask: server, router: server };
  }
  const [address, prefix] = settings.address.split("/");
  return {
    method: t("method.STATIC"),
    address: address!,
    mask: `${maskOf(Number(prefix))} (/${prefix})`,
    router: settings.router ?? t("adapter.none"),
  };
}

export function warningText(warning: ChangeWarning): string {
  switch (warning.code) {
    case "SAVED_SUBNET_OVERLAP":
      return t("changeWarning.SAVED_SUBNET_OVERLAP", { service: warning.service });
    case "SUBNET_OVERLAP":
      return t("changeWarning.SUBNET_OVERLAP", { name: warning.interface });
    default:
      return t(`changeWarning.${warning.code}`);
  }
}

export const serviceTitle = (adapter: AdapterIdentity, name: string | null) =>
  [adapter.interface, name].filter(Boolean).join(" · ");

/** Until a plan expires. Rust decides; this is only for the display. */
export function useSecondsLeft(expiresAt: number): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 500);
    return () => window.clearInterval(timer);
  }, []);
  return Math.max(Math.ceil((expiresAt - now) / 1000), 0);
}

function Plan({ pending }: { pending: PendingPlan }) {
  const { apply, discard, approveRoute, routeApproved } = useChange();
  const run = useCapture((state) => state.run);
  const { plan, expiresAt } = pending;
  const seconds = useSecondsLeft(expiresAt);
  const before = rows(plan.before.settings);
  const after = rows(plan.desired);
  const fields = ["method", "address", "mask", "router"] as const;

  return (
    <div className="approval" role="group" aria-label={t(`change.confirm.${plan.kind}`)}>
      <strong>{t(`change.confirm.${plan.kind}`)}</strong>{" "}
      <span className="mono">{serviceTitle(plan.adapter, plan.serviceName)}</span>
      <div className="change-plan">
        <table className="diff" data-testid="diff">
          <thead>
            <tr>
              <th />
              <th>{t("change.before")}</th>
              <th>{t("change.after")}</th>
            </tr>
          </thead>
          <tbody>
            {fields.map((field) => (
              <tr key={field} className={before[field] === after[field] ? "" : "changed"}>
                <th>{t(`change.row.${field}`)}</th>
                <td>{before[field]}</td>
                <td>{after[field]}</td>
              </tr>
            ))}
            <tr>
              <th>{t("change.row.inUse")}</th>
              <td>{plan.before.addresses.map(assignedText).join(", ") || t("adapter.none")}</td>
              <td>{t("change.readAfterwards")}</td>
            </tr>
          </tbody>
        </table>
        <ul className="change-warnings" data-testid="warnings">
          {plan.warnings.map((warning) => (
            <li key={JSON.stringify(warning)}>{warningText(warning)}</li>
          ))}
          {usesAdapter(run, plan.adapter.interface) && <li>{t("change.holdsCapture")}</li>}
          <li>{t("change.dialog")}</li>
          <li>{t("change.unverified")}</li>
        </ul>
      </div>
      {plan.defaultRoute && (
        <label className="check route-approval">
          <input
            type="checkbox"
            checked={routeApproved}
            onChange={(event) => approveRoute(event.target.checked)}
          />
          {t(`change.route.${plan.defaultRoute}`)}
        </label>
      )}
      <div className="actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={seconds === 0 || (plan.defaultRoute !== null && !routeApproved)}
          onClick={() => void apply()}
        >
          {t(`change.apply.${plan.kind}`)}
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

export type Tone = "ok" | "warn" | "bad";

function outcomeText(report: ChangeReport): [Tone, string] {
  switch (report.outcome) {
    case "STATIC_IN_USE":
    case "DHCP_WITH_LEASE":
      return ["ok", t(`change.outcome.${report.outcome}`)];
    case "DHCP_WITHOUT_LEASE":
      return ["warn", t("change.outcome.DHCP_WITHOUT_LEASE")];
    case "NOT_APPLIED":
      return ["warn", t("change.outcome.NOT_APPLIED", { reason: failureText(report.cause) })];
    case "FAILED": {
      const { rollback } = report;
      const back =
        rollback.status === "VERIFIED"
          ? t("change.rollback.VERIFIED")
          : t(`change.rollback.${rollback.status}`, { reason: failureText(rollback.cause) });
      const failed = t("change.outcome.FAILED", { reason: failureText(report.cause) });
      return [rollback.status === "VERIFIED" ? "warn" : "bad", `${failed} ${back}`];
    }
    case "RECOVERY": {
      const { result } = report;
      return result.status === "VERIFIED"
        ? ["ok", t("change.restored.VERIFIED")]
        : ["bad", t(`change.restored.${result.status}`, { reason: failureText(result.cause) })];
    }
  }
}

function Result({ plan, report }: { plan: ChangePlan; report: ChangeReport }) {
  const { state, discard } = useChange();
  const [tone, text] = outcomeText(report);
  const { observed, recordError } = report;
  const original = state?.lastChange?.original;
  return (
    <div data-testid="change-result">
      <div className={`notice ${tone}`} role="status">
        {text}
      </div>
      {recordError && (
        <div className="notice warn">
          {t("change.recordError", { reason: storageText(recordError) })}
        </div>
      )}
      <GapNotice />
      <dl className="kv">
        <div>
          <dt>{serviceTitle(plan.adapter, plan.serviceName)}</dt>
          <dd>
            {observed
              ? observed.addresses.map(assignedText).join(", ") || t("adapter.none")
              : t("unknown")}
          </dd>
        </div>
        <div>
          <dt>{t("adapter.gateway")}</dt>
          <dd>{observed?.gateway ?? t("unknown")}</dd>
        </div>
      </dl>
      {original && <ManualSteps service={plan.serviceName} settings={original} />}
      <div className="actions">
        <button type="button" className="toolbtn" onClick={discard}>
          {t("change.done")}
        </button>
      </div>
    </div>
  );
}

/** How to get the original settings back without TRACE. */
function ManualSteps({ service, settings }: { service: string | null; settings: Ipv4Settings }) {
  const { address, mask, router } = rows(settings);
  return (
    <section className="manual" aria-label={t("manual.title")}>
      <strong>{t("manual.title")}</strong>
      <ol>
        <li>{t("manual.open", { service: service ?? t("unknown") })}</li>
        {settings.method === "DHCP" ? (
          <li>
            {t("manual.dhcp")}
            {settings.clientId && ` ${t("manual.clientId", { id: settings.clientId })}`}
          </li>
        ) : (
          <li>
            {t(settings.router ? "manual.static" : "manual.staticNoRouter", {
              address,
              mask: mask.split(" ")[0]!,
              router,
            })}
          </li>
        )}
        <li>{t("manual.check")}</li>
      </ol>
    </section>
  );
}

function Recovery({ offer }: { offer: RecoveryOffer }) {
  const { busy, planRecovery, dismissRecovery } = useChange();
  const [confirming, setConfirming] = useState(false);
  const { record, current } = offer;
  const when = new Date(record.unixMillis).toLocaleString("sv-SE");
  return (
    <div className="approval" role="group" aria-label={t("recovery.title")}>
      <strong>{t("recovery.title")}</strong>{" "}
      <span className="mono">{serviceTitle(record.adapter, record.serviceName)}</span>
      <p className="tiny">{t("recovery.text", { when })}</p>
      <p>{t(`recovery.current.${current}`)}</p>
      <ManualSteps service={record.serviceName} settings={record.original} />
      <div className="actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={busy !== null || current === "ORIGINAL" || current === "ADAPTER_MISSING"}
          onClick={() => void planRecovery()}
        >
          {t("recovery.check")}
        </button>
        {confirming ? (
          <>
            <button
              type="button"
              className="toolbtn danger"
              disabled={busy !== null}
              onClick={() => void dismissRecovery()}
            >
              {t("recovery.confirmDismiss")}
            </button>
            <button type="button" className="toolbtn" onClick={() => setConfirming(false)}>
              {t("recovery.notYet")}
            </button>
          </>
        ) : (
          <button type="button" className="toolbtn" onClick={() => setConfirming(true)}>
            {t("recovery.dismiss")}
          </button>
        )}
      </div>
    </div>
  );
}
