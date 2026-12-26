import { useCapture, useView } from "../lib/capture";
import type { StreamSnapshot } from "../lib/contracts";
import { isTestStream, useGenerator } from "../lib/generator";
import { t } from "../lib/i18n";
import type { MessageKey } from "../lib/i18n";
import { isDemo } from "../lib/mode";
import { cameraLabel, streamId } from "../lib/packets";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";

/** The screens that exist. */
export type ViewName =
  | "overview"
  | "network"
  | "capture"
  | "diagnostics"
  | "generator"
  | "sessions"
  | "settings";

const views: { label: MessageKey; icon: IconName; view: ViewName }[] = [
  { label: "nav.overview", icon: "grid", view: "overview" },
  { label: "nav.network", icon: "network", view: "network" },
  { label: "nav.capture", icon: "activity", view: "capture" },
  { label: "nav.diagnostics", icon: "search", view: "diagnostics" },
  { label: "nav.generator", icon: "radio", view: "generator" },
  { label: "nav.sessions", icon: "history", view: "sessions" },
  { label: "nav.settings", icon: "settings", view: "settings" },
];

const activityTone = {
  ACTIVE: "ok",
  RECOVERED: "ok",
  QUIET: "warn",
  STALE: "bad",
} as const;

interface SidebarProps {
  current: ViewName;
  onOpen: (view: ViewName) => void;
}

export function Sidebar({ current, onOpen }: SidebarProps) {
  const streams = useView().latest?.metrics.streams ?? [];
  const provider = useCapture(
    ({ run, draft }) => run?.request.source.provider ?? draft.provider,
  );

  return (
    <aside className="sidebar">
      <div className="sectionlabel">{t("nav.workspace")}</div>
      <nav className="nav">
        {views.map(({ label, icon, view }) => (
          <button
            key={label}
            type="button"
            className={view === current ? "active" : ""}
            aria-current={view === current ? "page" : undefined}
            data-view={view}
            onClick={() => onOpen(view)}
          >
            <Icon name={icon} />
            <span>{t(label)}</span>
          </button>
        ))}
      </nav>
      <div className="side-divider" />
      <div className="sectionlabel">{t("streams.title")}</div>
      {streams.length === 0 && (
        <div className="tiny side-note">{t("streams.none")}</div>
      )}
      {streams.map((stream) => (
        <StreamRow key={streamId(stream.key)} stream={stream} />
      ))}
      <div className="side-bottom">
        <div className="session-card">
          <div className="tiny">{t("mode.title")}</div>
          <strong>{t(isDemo ? "mode.simulated" : `mode.${provider}`)}</strong>
          <div className="tiny">
            {t(isDemo ? "mode.simulatedNote" : `mode.${provider}.note`)}
          </div>
        </div>
        <div className="tiny">OLKIV LABS · TRACE</div>
      </div>
    </aside>
  );
}

function StreamRow({ stream }: { stream: StreamSnapshot }) {
  const { key, activity, movement } = stream;
  const id = streamId(key);
  const focused = useCapture((state) => state.focusedStream === id);
  const focusStream = useCapture((state) => state.focusStream);
  const ended = useCapture((state) => state.run?.phase === "ENDED");
  const test = useGenerator((state) => isTestStream(state.runs, key.src));
  return (
    <button
      type="button"
      className={`device ${focused ? "selected" : ""}`}
      aria-pressed={focused}
      onClick={() => focusStream(id)}
    >
      <i className={`dot ${ended ? "neutral" : activityTone[activity]}`} />
      <span>
        <strong>{cameraLabel(key.cameraId)}</strong>
        {test && <small className="warn">{t("testSignal.own")}</small>}
        <small className="mono">{key.src}</small>
        <small className="mono">
          → {key.dst.address ?? t("unknown")}:{key.dst.port}
        </small>
        <small>
          {ended
            ? t("activity.ended")
            : `${t(`activity.${activity}`)} · ${t(`movement.${movement}`)}`}
        </small>
      </span>
    </button>
  );
}
