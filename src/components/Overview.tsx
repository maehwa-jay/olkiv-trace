import { useEffect } from "react";
import {
  adapterId,
  adapterLabel,
  ipv4Methods,
  isUserAdapter,
  speedText,
} from "../lib/adapters";
import { useCapture, useCaptureStatus } from "../lib/capture";
import type { Adapter } from "../lib/contracts";
import { useChange } from "../lib/change";
import { shownDiagnosis, useDiagnostics } from "../lib/diagnostics";
import { useEvents } from "../lib/events";
import { eventText } from "../lib/eventText";
import { useRunningSignal } from "../lib/generator";
import { t } from "../lib/i18n";
import type { MessageKey } from "../lib/i18n";
import { when } from "../lib/recordings";
import { useRelayStatus } from "../lib/relay";
import { useSecondary } from "../lib/secondary";
import { eventTime, statusTag } from "./DiagnosticsView";
import { NicsNotice } from "./Notices";
import { runningActivities } from "../lib/overview";
import type { ActivityName } from "../lib/overview";
import type { ViewName } from "./Sidebar";

const REFRESH_MS = 1000;
export const RECENT_EVENTS = 5;

interface OverviewProps {
  onOpen: (view: ViewName) => void;
}

/** What a field engineer looks at first. Reads the stores of the other screens only. */
export function Overview({ onOpen }: OverviewProps) {
  return (
    <>
      <div className="pageheading">
        <div>
          <div className="eyebrow">{t("overview.eyebrow")}</div>
          <h1>{t("overview.title")}</h1>
          <div className="description">{t("overview.description")}</div>
        </div>
      </div>
      <NicsNotice />
      <div className="overview">
        <Adapters onOpen={onOpen} />
        <Activities onOpen={onOpen} />
        <Stages onOpen={onOpen} />
        <RecentEvents onOpen={onOpen} />
      </div>
    </>
  );
}

function Card({
  title,
  testId,
  link,
  onOpen,
  view,
  children,
}: {
  title: MessageKey;
  testId: string;
  link: MessageKey;
  view: ViewName;
  onOpen: (view: ViewName) => void;
  children: React.ReactNode;
}) {
  return (
    <section className="tablepanel overview-card" data-testid={testId}>
      <div className="panelhead">
        <strong>{t(title)}</strong>
        <div className="spacer" />
        <button type="button" className="chip" onClick={() => onOpen(view)}>
          {t(link)}
        </button>
      </div>
      <div className="panelbody">{children}</div>
    </section>
  );
}

function linkState(adapter: Adapter): "UP" | "DOWN" | "UNKNOWN" | "ABSENT" {
  return adapter.present ? adapter.link : "ABSENT";
}

const linkTone = {
  UP: "ok",
  DOWN: "bad",
  UNKNOWN: "warn",
  ABSENT: "bad",
} as const;

function Adapters({ onOpen }: OverviewProps) {
  const nics = useCapture((state) => state.nics);
  const adapters = (nics?.adapters ?? []).filter(isUserAdapter);
  return (
    <Card
      title="overview.adapters"
      testId="overview-adapters"
      link="overview.openNetwork"
      view="network"
      onOpen={onOpen}
    >
      {nics && adapters.length === 0 && (
        <div className="empty">{t("overview.noAdapters")}</div>
      )}
      {!nics && <div className="empty">{t("overview.reading")}</div>}
      {adapters.length > 0 && (
        <table className="packets overview-table">
          <thead>
            <tr>
              <th>{t("overview.adapter")}</th>
              <th>{t("overview.link")}</th>
              <th>{t("overview.address")}</th>
              <th>{t("overview.speed")}</th>
              <th>{t("overview.method")}</th>
            </tr>
          </thead>
          <tbody>
            {adapters.map((adapter) => {
              const state = linkState(adapter);
              const methods = ipv4Methods(adapter);
              return (
                <tr key={adapterId(adapter)} data-link={state}>
                  <td>{adapterLabel(adapter)}</td>
                  <td className={linkTone[state]}>
                    <span className="dot" /> {t(`link.${state}`)}
                  </td>
                  <td className="mono">
                    {adapter.ipv4.length === 0
                      ? "—"
                      : adapter.ipv4
                          .map(({ address, prefix }) =>
                            prefix === null ? address : `${address}/${prefix}`,
                          )
                          .join(", ")}
                  </td>
                  <td className="mono">{speedText(adapter.speedBps)}</td>
                  <td>
                    {methods.length === 0
                      ? "—"
                      : methods
                          .map((method) => t(`method.${method}`))
                          .join(", ")}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </Card>
  );
}

/** The same things that keep an update from being installed, as the UI knows them. */
function useActivities() {
  const run = useCapture((state) => state.run);
  const status = useCaptureStatus();
  const relay = useRelayStatus();
  const signal = useRunningSignal();
  const changing = useChange((state) => state.busy);
  const secondary = useSecondary((state) => state.busy);
  return runningActivities({ run, status, relay, signal, changing, secondary }).map(
    ({ name, status: detail }) => ({ name, detail: detail && t(`capture.${detail}`) }),
  );
}

const activityView: Record<ActivityName, ViewName> = {
  CAPTURE: "capture",
  RELAY: "capture",
  SIGNAL: "generator",
  CHANGE: "network",
  SECONDARY: "network",
};

function Activities({ onOpen }: OverviewProps) {
  const activities = useActivities();
  return (
    <Card
      title="overview.activities"
      testId="overview-activities"
      link="overview.openCapture"
      view="capture"
      onOpen={onOpen}
    >
      {activities.length === 0 ? (
        <div className="empty">{t("overview.idle")}</div>
      ) : (
        <ul className="overview-list">
          {activities.map(({ name, detail }) => (
            <li key={name} data-activity={name}>
              <button
                type="button"
                className="rowbtn"
                onClick={() => onOpen(activityView[name])}
              >
                <span className="dot ok" />{" "}
                <b>{t(`overview.activity.${name}`)}</b>
                {detail && <span className="muted"> · {detail}</span>}
              </button>
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}

function Stages({ onOpen }: OverviewProps) {
  const { diagnosis, error, refresh, viewing } = useDiagnostics();
  // The present state, also while the diagnostics screen shows a saved diagnosis.
  const shown = shownDiagnosis({ viewing: null, diagnosis });
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);
  let focus = "";
  if (shown)
    focus = shown.focus ? t(`stage.${shown.focus}`) : t("diagnostics.done");
  return (
    <Card
      title="overview.stages"
      testId="overview-stages"
      link="overview.openDiagnostics"
      view="diagnostics"
      onOpen={onOpen}
    >
      {viewing && <div className="tiny">{t("overview.presentState")}</div>}
      {error && <div className="notice bad">{t("overview.stagesFailed")}</div>}
      {!shown && !error && (
        <div className="empty">{t("diagnostics.reading")}</div>
      )}
      {shown && (
        <>
          <ol className="overview-stages">
            {shown.stages.map(({ stage, status }) => (
              <li key={stage} data-stage={stage} data-result={status}>
                <span>{t(`stage.${stage}`)}</span>
                <span className={`cell-tag ${statusTag[status]}`}>
                  {t(`stageStatus.${stage}.${status}`)}
                </span>
              </li>
            ))}
          </ol>
          <div className="tiny" data-testid="overview-focus">
            {t("overview.focus", { stage: focus })}
          </div>
        </>
      )}
    </Card>
  );
}

function RecentEvents({ onOpen }: OverviewProps) {
  const entries = useEvents((state) => state.entries);
  const recent = entries.slice(-RECENT_EVENTS).reverse();
  return (
    <Card
      title="overview.events"
      testId="overview-events"
      link="overview.openEvents"
      view="diagnostics"
      onOpen={(view) => {
        useDiagnostics.getState().showTab("EVENTS");
        onOpen(view);
      }}
    >
      {recent.length === 0 ? (
        <div className="empty">{t("overview.noEvents")}</div>
      ) : (
        <ul className="overview-list">
          {recent.map(({ unixMillis, event }, index) => (
            <li key={`${unixMillis}-${index}`}>
              <span className="mono muted" title={when(unixMillis)}>
                {eventTime(unixMillis)}
              </span>{" "}
              {eventText(event)}
            </li>
          ))}
        </ul>
      )}
    </Card>
  );
}
