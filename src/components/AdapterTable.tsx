import { useState } from "react";
import {
  adapterId,
  adapterTitle,
  ipv4Methods,
  isUserAdapter,
  speedText,
} from "../lib/adapters";
import { useCapture } from "../lib/capture";
import type { Adapter } from "../lib/contracts";
import { t } from "../lib/i18n";
import { useNetwork } from "../lib/network";
import { Icon } from "./Icon";

const columns = ["interface", "kind", "link", "speed", "ipv4", "method", "change"] as const;

export const linkState = (adapter: Adapter) => (adapter.present ? adapter.link : "ABSENT");
export const linkTone = { UP: "ok", DOWN: "bad", UNKNOWN: "neutral", ABSENT: "neutral" };

/** The adapters as macOS reports them now. Selecting one changes nothing in macOS. */
export function AdapterTable() {
  const nics = useCapture((state) => state.nics);
  const selected = useNetwork((state) => state.selected);
  const [showAll, setShowAll] = useState(false);

  const all = nics?.adapters ?? [];
  const shown = all.filter(
    (adapter) => showAll || isUserAdapter(adapter) || adapterId(adapter) === selected,
  );
  const system = all.filter((adapter) => !isUserAdapter(adapter)).length;

  return (
    <section className="tablepanel adapters" aria-label={t("adapters.title")}>
      <div className="panelhead">
        <strong>{t("adapters.title")}</strong>
        <div className="spacer" />
        {system > 0 && (
          <label className="check">
            <input
              type="checkbox"
              checked={showAll}
              onChange={(event) => setShowAll(event.target.checked)}
            />
            {t("adapters.showAll", { count: system })}
          </label>
        )}
      </div>
      <div className="table-scroll">
        <table className="packets">
          <thead>
            <tr>
              {columns.map((column) => (
                <th key={column} className={`adapter-${column}`}>
                  {t(`adapters.${column}`)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {shown.map((adapter) => (
              <Row
                key={adapterId(adapter)}
                adapter={adapter}
                selected={adapterId(adapter) === selected}
              />
            ))}
          </tbody>
        </table>
        {shown.length === 0 && (
          <div className="empty">{t(nics ? "adapters.none" : "adapters.reading")}</div>
        )}
      </div>
    </section>
  );
}

function Row({ adapter, selected }: { adapter: Adapter; selected: boolean }) {
  const select = useNetwork((state) => state.select);
  const { bsdName, kind, ipv4, speedBps } = adapter;
  const link = linkState(adapter);
  const title = adapterTitle(adapter);
  const methods = ipv4Methods(adapter);
  const choose = () => select(adapterId(adapter));
  return (
    <tr className={selected ? "selected" : ""} data-adapter={bsdName ?? ""} onClick={choose}>
      <td title={title ?? undefined}>
        {/* For the keyboard. Its click also reaches the row. */}
        <button type="button" className="rowbtn" aria-pressed={selected}>
          <b>{bsdName ?? "—"}</b> {title}
        </button>
      </td>
      <td>{t(`adapterKind.${kind}`)}</td>
      <td className={linkTone[link]}>{t(`link.${link}`)}</td>
      <td>{speedText(speedBps)}</td>
      <td title={ipv4.map(({ address }) => address).join(", ")}>
        {ipv4[0] ? `${ipv4[0].address}/${ipv4[0].prefix ?? "?"}` : "—"}
        {ipv4.length > 1 && ` +${ipv4.length - 1}`}
      </td>
      <td>{methods.map((method) => t(`method.${method}`)).join(" / ") || "—"}</td>
      <td title={t(`lock.${kind}`)}>
        {kind === "ETHERNET" ? (
          <span className="neutral">{adapter.present ? t("adapters.changeable") : "—"}</span>
        ) : (
          <span className="cell-tag bad locked">
            <Icon name="lock" /> {t("adapters.locked")}
          </span>
        )}
      </td>
    </tr>
  );
}
