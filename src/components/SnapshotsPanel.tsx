import { useEffect, useState } from "react";
import { speedText } from "../lib/adapters";
import type {
  AdapterDifference,
  ComparedSide,
  Difference,
  DifferenceKind,
  FieldDifference,
  RouteDifference,
  RouteVia,
  SnapshotEntry,
} from "../lib/contracts";
import { snapshotErrorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";
import { when } from "../lib/recordings";
import { kindCounts, useSnapshots } from "../lib/snapshots";
import { nextHopText } from "./RoutesPanel";

const kinds: DifferenceKind[] = ["ADDED", "REMOVED", "CHANGED", "UNKNOWN", "SAME"];
const kindTag: Record<DifferenceKind, string> = {
  ADDED: "",
  REMOVED: "bad",
  CHANGED: "other",
  UNKNOWN: "unknown",
  SAME: "unknown",
};

/** Records of the network settings. Reads and compares only; nothing here restores one. */
export function SnapshotsPanel() {
  const { list, name, busy, error, saved, refresh, rename, take } = useSnapshots();
  useEffect(() => void refresh(), [refresh]);
  const full = list !== null && list.snapshots.length >= list.limit;
  return (
    <div className="panelbody snapshots" role="tabpanel" aria-label={t("snapshots.title")}>
      <div className="probe-forms">
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void take();
          }}
        >
          <label>
            {t("snapshots.name")}
            <input
              className="control"
              placeholder={t("snapshots.namePlaceholder")}
              value={name}
              onChange={(event) => rename(event.target.value)}
            />
          </label>
          <button
            type="submit"
            className="toolbtn primary"
            disabled={busy || full || name.trim() === ""}
          >
            {t("snapshots.take")}
          </button>
        </form>
        <p className="tiny">{t("snapshots.note")}</p>
      </div>
      {list?.damagedFile && (
        <div className="notice warn">{t("snapshots.damaged", { path: list.damagedFile })}</div>
      )}
      {full && <div className="notice warn">{t("snapshots.full", { limit: list.limit })}</div>}
      {error && (
        <div className="notice bad" role="alert">
          {snapshotErrorText(error)}
        </div>
      )}
      {saved && (
        <div className="notice" role="status">
          {t("snapshots.savedFile", { file: saved })}
        </div>
      )}
      {list && <Saved entries={list.snapshots} limit={list.limit} />}
      {list !== null && list.snapshots.length > 0 && <Compare entries={list.snapshots} />}
      <Report />
    </div>
  );
}

function Saved({ entries, limit }: { entries: SnapshotEntry[]; limit: number }) {
  const { busy, remove } = useSnapshots();
  const [confirming, setConfirming] = useState<number | null>(null);
  return (
    <section className="results" aria-label={t("snapshots.saved")}>
      <div className="results-head">
        <strong>{t("snapshots.saved")}</strong>
        <span>{t("snapshots.count", { count: entries.length, limit })}</span>
      </div>
      {entries.length === 0 ? (
        <div className="empty">{t("snapshots.none")}</div>
      ) : (
        <table className="packets">
          <thead>
            <tr>
              <th>{t("snapshots.name")}</th>
              <th className="snapshot-time">{t("snapshots.time")}</th>
              <th className="snapshot-action">{t("snapshots.action")}</th>
            </tr>
          </thead>
          <tbody>
            {entries.toReversed().map(({ id, name, takenUnixMillis }) => (
              <tr key={id} data-snapshot={id}>
                <td>{name}</td>
                <td>{when(takenUnixMillis)}</td>
                <td>
                  <div className="actions">
                    {confirming === id ? (
                      <>
                        <button
                          type="button"
                          className="toolbtn danger"
                          disabled={busy}
                          onClick={() => {
                            setConfirming(null);
                            void remove(id);
                          }}
                        >
                          {t("profiles.confirmDelete")}
                        </button>
                        <button
                          type="button"
                          className="toolbtn"
                          onClick={() => setConfirming(null)}
                        >
                          {t("profiles.keep")}
                        </button>
                      </>
                    ) : (
                      <button
                        type="button"
                        className="toolbtn"
                        disabled={busy}
                        aria-label={t("snapshots.delete", { name })}
                        onClick={() => setConfirming(id)}
                      >
                        {t("profiles.delete")}
                      </button>
                    )}
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}

const entryText = ({ name, takenUnixMillis }: SnapshotEntry) =>
  `${name} · ${when(takenUnixMillis)}`;

function Compare({ entries }: { entries: SnapshotEntry[] }) {
  const { before, after, busy, choose, compare } = useSnapshots();
  const options = entries.toReversed().map((entry) => (
    <option key={entry.id} value={entry.id}>
      {entryText(entry)}
    </option>
  ));
  return (
    <form
      className="fields compare"
      onSubmit={(event) => {
        event.preventDefault();
        void compare();
      }}
    >
      <label>
        {t("snapshots.before")}
        <select
          className="control"
          value={before ?? ""}
          onChange={(event) => choose({ before: Number(event.target.value) })}
        >
          {options}
        </select>
      </label>
      <label>
        {t("snapshots.after")}
        <select
          className="control"
          value={after ?? ""}
          onChange={(event) =>
            choose({ after: event.target.value === "" ? null : Number(event.target.value) })
          }
        >
          <option value="">{t("snapshots.now")}</option>
          {options}
        </select>
      </label>
      <button type="submit" className="toolbtn" disabled={busy || before === null}>
        {t("snapshots.compare")}
      </button>
    </form>
  );
}

const sideText = ({ snapshot, takenUnixMillis }: ComparedSide): string =>
  snapshot ? entryText(snapshot) : `${t("snapshots.now")} · ${when(takenUnixMillis)}`;

function Report() {
  const { report, busy, save } = useSnapshots();
  const [same, setSame] = useState(false);
  if (!report) return null;
  const { before, after, comparison } = report;
  const counts = kindCounts(report);
  const shown = ({ kind }: { kind: DifferenceKind }) => same || kind !== "SAME";
  const adapters = comparison.adapters.filter(shown);
  const routes = comparison.routes.filter(shown);
  const nothing = adapters.length === 0 && routes.length === 0 && !shown(comparison.dns);
  return (
    <section className="results" aria-label={t("snapshots.result")} data-testid="comparison">
      <div className="results-head">
        <strong>{t("snapshots.result")}</strong>
        <div className="spacer" />
        <label className="check">
          <input
            type="checkbox"
            checked={same}
            onChange={(event) => setSame(event.target.checked)}
          />
          {t("snapshots.showSame")}
        </label>
        <button type="button" className="toolbtn" disabled={busy} onClick={() => void save()}>
          {t("snapshots.save")}
        </button>
      </div>
      <p className="tiny" data-testid="comparison-counts">
        {kinds.map((kind) => `${t(`difference.${kind}`)} ${count(counts[kind])}`).join(" · ")}
      </p>
      {!comparison.routesKnown && (
        <div className="notice warn">{t("snapshots.routesUnknown")}</div>
      )}
      {nothing ? (
        <div className="empty">{t("snapshots.noDifference")}</div>
      ) : (
        <table className="packets">
          <thead>
            <tr>
              <th className="compare-item">{t("snapshots.item")}</th>
              <th className="compare-kind">{t("snapshots.kind")}</th>
              <th title={sideText(before)}>{t("snapshots.before")}</th>
              <th title={sideText(after)}>{t("snapshots.after")}</th>
            </tr>
          </thead>
          <tbody>
            <tr>
              <td />
              <td />
              <td className="evidence">{sideText(before)}</td>
              <td className="evidence">{sideText(after)}</td>
            </tr>
          </tbody>
          {adapters.map((adapter, index) => (
            <AdapterRows key={index} adapter={adapter} fields={adapter.fields.filter(shown)} />
          ))}
          {shown(comparison.dns) && (
            <tbody data-item="dns">
              <ValueRow
                label={t("snapshots.dns")}
                difference={comparison.dns}
                text={(server) => server}
                group
              />
            </tbody>
          )}
          {routes.length > 0 && (
            <tbody data-item="routes">
              <tr className="compare-group">
                <td colSpan={4}>
                  <b>{t("routes.table")}</b>
                </td>
              </tr>
              {routes.map((route, index) => (
                <ValueRow key={index} label={routeLabel(route)} difference={route} text={viaText} />
              ))}
            </tbody>
          )}
        </table>
      )}
    </section>
  );
}

function AdapterRows({
  adapter: { interface: bsdName, label, matched, kind },
  fields,
}: {
  adapter: AdapterDifference;
  fields: FieldDifference[];
}) {
  return (
    <tbody data-item={bsdName ?? label ?? "?"}>
      <tr className="compare-group">
        <td>
          <b>{[bsdName, label].filter(Boolean).join(" · ") || t("unknown")}</b>
        </td>
        <td>
          <KindTag kind={kind} />
        </td>
        <td colSpan={2} className="evidence">
          {t(`matched.${matched}`)}
        </td>
      </tr>
      {fields.map((field) => (
        <ValueRow
          key={`${field.field} ${field.key}`}
          label={
            t(`snapshotField.${field.field}`) +
            (field.field === "METHOD" && field.key ? ` · ${field.key}` : "")
          }
          difference={field}
          text={(value) => fieldText(field, value)}
        />
      ))}
    </tbody>
  );
}

const KindTag = ({ kind }: { kind: DifferenceKind }) => (
  <span className={`cell-tag ${kindTag[kind]}`}>{t(`difference.${kind}`)}</span>
);

function ValueRow<T>({
  label,
  difference: { kind, before, after },
  text,
  group = false,
}: {
  label: string;
  difference: Difference<T>;
  text: (value: T) => string;
  /** Belongs to no adapter above it. */
  group?: boolean;
}) {
  const side = (values: T[] | null) => {
    if (values === null) return t("unknown");
    return values.length === 0 ? t("adapter.none") : values.map(text).join(", ");
  };
  return (
    <tr data-kind={kind} className={group ? "compare-group" : ""}>
      <td className={group ? "" : "compare-label"}>{group ? <b>{label}</b> : label}</td>
      <td>
        <KindTag kind={kind} />
      </td>
      <td>{side(before)}</td>
      <td>{side(after)}</td>
    </tr>
  );
}

function fieldText({ field }: FieldDifference, value: string): string {
  switch (field) {
    case "PRESENT":
    case "PRIMARY":
      return t(value === "YES" ? "snapshots.yes" : "snapshots.no");
    case "LINK":
      return t(value === "UP" ? "link.UP" : "link.DOWN");
    case "SPEED":
      return speedText(Number(value));
    case "METHOD":
      return t(`snapshotMethod.${value as "DHCP" | "STATIC" | "OTHER" | "DISABLED"}`);
    default:
      return value;
  }
}

const viaText = ({ hop, interface: name }: RouteVia): string =>
  `${nextHopText(hop)} · ${name ?? t("unknown")}`;

function routeLabel({ destination, prefix, scoped }: RouteDifference): string {
  const isDefault = destination === "0.0.0.0" && prefix === 0;
  const name = isDefault ? t("routes.default") : `${destination}/${prefix ?? t("unknown")}`;
  return scoped ? `${name} (${t("routeUse.SCOPED")})` : name;
}
