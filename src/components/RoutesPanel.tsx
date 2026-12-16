import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { adapterTitle } from "../lib/adapters";
import { useCapture } from "../lib/capture";
import type { Neighbor, NextHop, RouteAnswer, RouteEntry } from "../lib/contracts";
import { routeErrorText } from "../lib/errors";
import { t } from "../lib/i18n";
import { clockTime, count } from "../lib/packets";
import { isDefaultRoute, useRoutes } from "../lib/routes";
import type { Reading } from "../lib/routes";

const time = (readAt: number) => clockTime(readAt * 1000).slice(0, 8);

/** The routes and the ARP cache of macOS. Nothing here sends or changes anything. */
export function RoutesPanel() {
  const { routes, neighbors, reading, refresh } = useRoutes();
  const [copies, setCopies] = useState(false);
  useEffect(() => void refresh(), [refresh]);

  const copied = routes?.rows?.filter(({ cloned }) => cloned).length ?? 0;
  return (
    <div className="panelbody routes" role="tabpanel" aria-label={t("routes.title")}>
      <Lookup />
      <div className="results-head">
        <span>{t("routes.note")}</span>
        <div className="spacer" />
        {routes && (
          <span className="mono" data-testid="routes-read">
            {t("routes.readAt", { time: time(routes.readAt) })}
          </span>
        )}
        <button
          type="button"
          className="toolbtn"
          disabled={reading}
          onClick={() => void refresh()}
        >
          {t("routes.refresh")}
        </button>
      </div>
      <Table
        title={t("routes.table")}
        empty={t("routes.none")}
        columns={["destination", "nextHop", "interface", "use"]}
        reading={routes}
        shown={(route) => copies || !route.cloned}
        row={(route, index) => <RouteRow key={index} route={route} />}
      >
        {copied > 0 && (
          <label className="check">
            <input
              type="checkbox"
              checked={copies}
              onChange={(event) => setCopies(event.target.checked)}
            />
            {t("routes.showCopies", { count: count(copied) })}
          </label>
        )}
      </Table>
      <Table
        title={t("neighbors.title")}
        empty={t("neighbors.none")}
        columns={["address", "mac", "interface", "state"]}
        reading={neighbors}
        row={(neighbor, index) => <NeighborRow key={index} neighbor={neighbor} />}
      />
      <p className="tiny">{t("neighbors.note")}</p>
    </div>
  );
}

function Lookup() {
  const { target, answer, lookupError, edit, lookup } = useRoutes();
  return (
    <>
      <div className="probe-forms">
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void lookup();
          }}
        >
          <label>
            {t("lookup.target")}
            <input
              className="control mono"
              placeholder={t("discovery.targetPlaceholder")}
              spellCheck={false}
              value={target}
              onChange={(event) => edit(event.target.value)}
            />
          </label>
          <button type="submit" className="toolbtn" disabled={target.trim() === ""}>
            {t("lookup.ask")}
          </button>
        </form>
        <p className="tiny">{t("lookup.hint")}</p>
      </div>
      {lookupError && (
        <div className="notice bad" role="alert">
          {routeErrorText(lookupError)}
        </div>
      )}
      {answer && <Answer answer={answer.value} readAt={answer.readAt} />}
    </>
  );
}

function Answer({ answer, readAt }: { answer: RouteAnswer; readAt: number }) {
  const name = useInterfaceName();
  return (
    <div className="lookup-answer" role="status" data-testid="lookup-answer">
      <strong>{t("lookup.answer", { address: answer.target, time: time(readAt) })}</strong>
      {answer.state === "NO_ROUTE" ? (
        <p>{t("lookup.NO_ROUTE")}</p>
      ) : (
        <>
          <dl className="kv">
            <div>
              <dt>{t("routes.interface")}</dt>
              <dd>{name(answer.route.interface)}</dd>
            </div>
            <div>
              <dt>{t("routes.nextHop")}</dt>
              <dd>
                {answer.source === answer.target
                  ? t("lookup.ownAddress")
                  : nextHopText(answer.route.nextHop)}
              </dd>
            </div>
            <div>
              <dt>{t("lookup.source")}</dt>
              <dd>{answer.source ?? t("unknown")}</dd>
            </div>
            <div>
              <dt>{t("lookup.route")}</dt>
              <dd>{destinationText(answer.route)}</dd>
            </div>
          </dl>
          <p className="tiny">{t("lookup.note")}</p>
        </>
      )}
    </div>
  );
}

/** The name macOS uses for the interface, next to its BSD name. */
function useInterfaceName() {
  const adapters = useCapture((state) => state.nics?.adapters);
  return (bsdName: string | null): string => {
    if (bsdName === null) return t("unknown");
    const adapter = adapters?.find((adapter) => adapter.bsdName === bsdName);
    const title = adapter && adapterTitle(adapter);
    return title ? `${bsdName} · ${title}` : bsdName;
  };
}

export function nextHopText(nextHop: NextHop): string {
  if (nextHop.kind !== "GATEWAY") return t(`nextHop.${nextHop.kind}`);
  return nextHop.address ?? t("nextHop.notIpv4");
}

const destinationText = (route: RouteEntry): string =>
  isDefaultRoute(route)
    ? t("routes.default")
    : `${route.destination}/${route.prefix ?? t("unknown")}`;

function Table<T>({
  title,
  empty,
  columns,
  reading,
  shown = () => true,
  row,
  children,
}: {
  title: string;
  empty: string;
  columns: readonly ("destination" | "nextHop" | "interface" | "use" | "address" | "mac" | "state")[];
  reading: Reading<T> | null;
  shown?: (row: T) => boolean;
  row: (row: T, index: number) => ReactNode;
  children?: ReactNode;
}) {
  const rows = reading?.rows?.filter(shown);
  return (
    <section className="results" aria-label={title}>
      <div className="results-head">
        <strong>{title}</strong>
        {rows && <span>{count(rows.length)}</span>}
        <div className="spacer" />
        {children}
      </div>
      {reading?.error && (
        <div className="notice bad" role="alert">
          {routeErrorText(reading.error)}
        </div>
      )}
      {rows?.length === 0 && <div className="empty">{empty}</div>}
      {rows !== undefined && rows.length > 0 && (
        <table className="packets">
          <thead>
            <tr>
              {columns.map((column) => (
                <th key={column} className={`route-${column}`}>
                  {t(`routes.${column}`)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>{rows.map(row)}</tbody>
        </table>
      )}
    </section>
  );
}

function RouteRow({ route }: { route: RouteEntry }) {
  const name = useInterfaceName();
  const use = route.cloned ? "COPY" : route.scoped ? "SCOPED" : "ALL";
  return (
    <tr data-route={`${route.destination}/${route.prefix ?? "?"}`}>
      <td>
        {isDefaultRoute(route) ? (
          <span className={`cell-tag ${route.scoped ? "unknown" : ""}`}>{t("routes.default")}</span>
        ) : (
          destinationText(route)
        )}
      </td>
      <td className={route.nextHop.kind === "BLOCKED" ? "bad" : ""}>{nextHopText(route.nextHop)}</td>
      <td>{name(route.interface)}</td>
      <td className="evidence">{t(`routeUse.${use}`)}</td>
    </tr>
  );
}

function NeighborRow({ neighbor }: { neighbor: Neighbor }) {
  const name = useInterfaceName();
  const { address, mac, state, group } = neighbor;
  return (
    <tr data-neighbor={address}>
      <td>{address}</td>
      <td>{mac ?? t("unknown")}</td>
      <td>{name(neighbor.interface)}</td>
      <td className="evidence">
        {group && `${t("neighbors.group")} `}
        {t(`neighborState.${state}`)}
      </td>
    </tr>
  );
}
