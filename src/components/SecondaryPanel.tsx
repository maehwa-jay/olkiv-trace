import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { adapterLabel, maskOf } from "../lib/adapters";
import { useCapture, usesAdapter } from "../lib/capture";
import type {
  NewService,
  Ownership,
  OwnershipRecord,
  SecondaryPlan,
  SecondaryReport,
} from "../lib/contracts";
import { failureText, secondaryErrorText, storageText } from "../lib/errors";
import { t } from "../lib/i18n";
import { findById, useNetwork } from "../lib/network";
import { isOwned, useSecondary } from "../lib/secondary";
import type { PendingSecondary } from "../lib/secondary";
import { assignedText, serviceTitle, useSecondsLeft, warningText } from "./ChangePanel";
import type { Tone } from "./ChangePanel";
import { GapNotice } from "./Notices";

/** One step at a time: address, plan, change, result. The adapter keeps what it has. */
export function SecondaryPanel() {
  const { pending, busy, result, overview, error, refresh } = useSecondary();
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
  else if (overview?.record) {
    step = <Added record={overview.record} ownership={overview.ownership ?? "UNKNOWN"} />;
  } else step = <AddressForm />;

  return (
    <div className="panelbody" role="tabpanel" aria-label={t("secondary.title")}>
      {overview?.damagedRecord && (
        <div className="notice warn">
          {t("secondary.damaged", { path: overview.damagedRecord })}
        </div>
      )}
      {error && (
        <div className="notice bad" role="alert">
          {secondaryErrorText(error)}
        </div>
      )}
      {step}
    </div>
  );
}

function AddressForm() {
  const { draft, busy, edit, plan } = useSecondary();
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
  return (
    <form
      aria-label={t("secondary.form")}
      onSubmit={(event) => {
        event.preventDefault();
        void plan();
      }}
    >
      <div className="tiny">{t("secondary.for", { adapter: adapterLabel(adapter) })}</div>
      <fieldset className="settings" disabled={busy !== null}>
        <div className="fields change-fields">
          <label>
            {t("secondary.address")}
            <input
              className="control mono"
              placeholder={t("profiles.ipv4Placeholder")}
              spellCheck={false}
              value={draft.address}
              onChange={(event) => edit({ address: event.target.value })}
            />
          </label>
          <label>
            {t("secondary.target")}
            <input
              className="control mono"
              placeholder={t("change.routerPlaceholder")}
              spellCheck={false}
              value={draft.target}
              onChange={(event) => edit({ target: event.target.value })}
            />
          </label>
        </div>
      </fieldset>
      <p className="tiny">{t("secondary.prefixNote")}</p>
      <p className="tiny">{t("secondary.duplicateNote")}</p>
      <div className="actions">
        <button type="submit" className="toolbtn primary" disabled={busy !== null}>
          {t("secondary.check")}
        </button>
      </div>
    </form>
  );
}

/** Rows of the plan that show what has to stay, then the two that change. */
function differences({ kind, before, service, route, ...plan }: SecondaryPlan) {
  const addresses = before.addresses.map(assignedText);
  const after =
    kind === "ADD"
      ? [...addresses, service.address]
      : addresses.filter((address) => address !== service.address);
  const none = t("adapter.none");
  const same = (label: "method" | "gateway" | "defaultRoute" | "dns", value: string) => ({
    label,
    before: value,
    after: value,
  });
  const method = before.settings?.method ?? "OTHER";
  return [
    { label: "addresses", before: addresses.join(", ") || none, after: after.join(", ") || none },
    {
      label: "route",
      before: kind === "ADD" ? none : route,
      after: kind === "ADD" ? route : none,
    },
    same("method", t(`method.${method}`)),
    same("gateway", before.gateway ?? none),
    same("defaultRoute", plan.defaultInterface ?? none),
    same("dns", plan.nameServers === null ? t("unknown") : plan.nameServers.join(", ") || none),
  ] as const;
}

function Plan({ pending }: { pending: PendingSecondary }) {
  const { apply, discard, overview } = useSecondary();
  const run = useCapture((state) => state.run);
  const { plan, expiresAt } = pending;
  const seconds = useSecondsLeft(expiresAt);
  const locked = plan.kind === "ADD" && !overview?.writeVerified;
  return (
    <div className="approval" role="group" aria-label={t(`secondary.confirm.${plan.kind}`)}>
      <strong>{t(`secondary.confirm.${plan.kind}`)}</strong>{" "}
      <span className="mono">{serviceTitle(plan.adapter, plan.serviceName)}</span>
      <div className="change-plan">
        <div>
          <table className="diff" data-testid="diff">
            <thead>
              <tr>
                <th />
                <th>{t("secondary.now")}</th>
                <th>{t("change.after")}</th>
              </tr>
            </thead>
            <tbody>
              {differences(plan).map(({ label, before, after }) => (
                <tr key={label} className={before === after ? "" : "changed"}>
                  <th>{t(`secondary.row.${label}`)}</th>
                  <td>{before}</td>
                  <td>{after}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {locked && (
            <div className="notice warn" data-testid="write-lock">
              {t("secondary.locked")}
            </div>
          )}
        </div>
        <ul className="change-warnings" data-testid="warnings">
          {plan.kind === "ADD" && <li>{t("secondary.duplicateNote")}</li>}
          {plan.warnings.map((warning) => (
            <li key={JSON.stringify(warning)}>{warningText(warning)}</li>
          ))}
          {usesAdapter(run, plan.adapter.interface) && <li>{t("change.holdsCapture")}</li>}
          <li>{t(`secondary.effect.${plan.kind}`, { name: plan.service.name })}</li>
          <li>{t("change.dialog")}</li>
          <li>{t("secondary.unverified")}</li>
        </ul>
      </div>
      <div className="actions pinned">
        <button
          type="button"
          className="toolbtn primary"
          disabled={seconds === 0 || locked}
          onClick={() => void apply()}
        >
          {t(`secondary.apply.${plan.kind}`)}
        </button>
        <button type="button" className="toolbtn" onClick={discard}>
          {t("approval.discard")}
        </button>
        <span className={`tiny ${seconds === 0 ? "warn" : ""}`}>
          {seconds === 0 ? t("approval.expired") : t("approval.expires", { seconds })}
        </span>
      </div>
      {locked && <ManualAddition plan={plan} />}
    </div>
  );
}

function outcomeText(report: SecondaryReport): [Tone, string] {
  switch (report.outcome) {
    case "ADDED":
      return ["ok", t("secondary.outcome.ADDED")];
    case "NOT_ADDED":
      return ["warn", t("secondary.outcome.NOT_ADDED", { reason: failureText(report.cause) })];
    case "ADD_FAILED": {
      const { removal } = report;
      const failed = t("secondary.outcome.ADD_FAILED", { reason: failureText(report.cause) });
      const back =
        removal.status === "VERIFIED"
          ? t("secondary.takenBack.VERIFIED")
          : t(`secondary.takenBack.${removal.status}`, { reason: failureText(removal.cause) });
      return [removal.status === "VERIFIED" ? "warn" : "bad", `${failed} ${back}`];
    }
    case "REMOVAL": {
      const { result } = report;
      return result.status === "VERIFIED"
        ? ["ok", t("secondary.removed.VERIFIED")]
        : ["bad", t(`secondary.removed.${result.status}`, { reason: failureText(result.cause) })];
    }
  }
}

function Result({ plan, report }: { plan: SecondaryPlan; report: SecondaryReport }) {
  const { overview, discard } = useSecondary();
  const [tone, text] = outcomeText(report);
  const { observed, recordError } = report;
  return (
    <div data-testid="secondary-result">
      <div className={`notice ${tone}`} role="status">
        {text}
      </div>
      {recordError && (
        <div className="notice warn">
          {t("secondary.recordError", { reason: storageText(recordError) })}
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
      </dl>
      {overview?.record && <ManualRemoval service={plan.service} />}
      <div className="actions">
        <button type="button" className="toolbtn" onClick={discard}>
          {t("change.done")}
        </button>
      </div>
    </div>
  );
}

/** The address on record. TRACE offers the removal only when it is certainly its own. */
function Added({ record, ownership }: { record: OwnershipRecord; ownership: Ownership }) {
  const { busy, planRemoval, forget } = useSecondary();
  const [confirming, setConfirming] = useState(false);
  const { adapter, service } = record.owned;
  const when = new Date(record.unixMillis).toLocaleString("sv-SE");
  const owned = isOwned(ownership);
  return (
    <div className="approval" role="group" aria-label={t("secondary.record")}>
      <strong>{t("secondary.record")}</strong>{" "}
      <span className="mono">
        {service.address} · {serviceTitle(adapter, record.serviceName)}
      </span>
      <p className="tiny">{t("secondary.recordText", { when })}</p>
      {record.state === "PENDING" && <p>{t("secondary.pending")}</p>}
      <p data-testid="ownership">{t(`ownership.${ownership}`)}</p>
      <ManualRemoval service={service} />
      <div className="actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={busy !== null || !owned}
          onClick={() => void planRemoval()}
        >
          {t("secondary.checkRemoval")}
        </button>
        {!owned &&
          ownership !== "UNKNOWN" &&
          (confirming ? (
            <>
              <button
                type="button"
                className="toolbtn danger"
                disabled={busy !== null}
                onClick={() => void forget()}
              >
                {t("secondary.confirmForget")}
              </button>
              <button type="button" className="toolbtn" onClick={() => setConfirming(false)}>
                {t("recovery.notYet")}
              </button>
            </>
          ) : (
            <button type="button" className="toolbtn" onClick={() => setConfirming(true)}>
              {t("secondary.forget")}
            </button>
          ))}
      </div>
    </div>
  );
}

function ManualAddition({ plan: { adapter, serviceName, service } }: { plan: SecondaryPlan }) {
  const [address, prefix] = service.address.split("/");
  return (
    <section className="manual" aria-label={t("secondary.manual.add")}>
      <strong>{t("secondary.manual.add")}</strong>
      <ol>
        <li>{t("secondary.manual.addService", { adapter: serviceTitle(adapter, serviceName) })}</li>
        <li>
          {t("manual.staticNoRouter", { address: address!, mask: maskOf(Number(prefix)) })}
        </li>
      </ol>
    </section>
  );
}

/** How to take the address away without TRACE. */
function ManualRemoval({ service }: { service: NewService }) {
  return (
    <section className="manual" aria-label={t("secondary.manual.remove")}>
      <strong>{t("secondary.manual.remove")}</strong>
      <ol>
        <li>{t("secondary.manual.removeService", { name: service.name })}</li>
        <li>{t("secondary.manual.compare", { address: service.address })}</li>
      </ol>
    </section>
  );
}
