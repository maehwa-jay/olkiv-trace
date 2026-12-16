import { useCapture, useCaptureStatus } from "../lib/capture";
import { healthCounters, healthSteps, permission, skipReasons } from "../lib/health";
import type { Counter } from "../lib/health";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";
import { PointSelect, usePoint } from "./PointSelect";
import { statusTone } from "./Toolbar";

const NONE = "—";

/** Unknown is written out, so that it is never taken for zero. */
const counterText = (value: Counter): string =>
  value === undefined ? NONE : value === null ? t("unknown") : count(value);

type Rows = readonly (readonly [name: string, label: string, value: string, tone?: string])[];

function Pairs({ rows, id }: { rows: Rows; id: string }) {
  return (
    <dl className="kv" data-testid={id}>
      {rows.map(([name, label, value, tone = ""]) => (
        <div key={name} data-row={name}>
          <dt>{label}</dt>
          <dd className={tone}>{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** How this capture listens, what it misses, and what to do when nothing arrives. */
export function HealthInspector() {
  const { run, draft, error, live } = useCapture();
  const status = useCaptureStatus();
  const point = usePoint();
  const { latest } = live;
  const provider = run?.request.source.provider ?? draft.provider;
  const direct = provider === "DIRECT_UDP";

  const source = run?.request.source;
  const typedPort = draft.port.trim();
  const name = source ? source.interface : draft.interface || null;
  const address = source?.provider === "DIRECT_UDP" ? source.address : draft.address;
  const port = source?.provider === "DIRECT_UDP" ? String(source.port) : typedPort || NONE;
  let filter = typedPort && `udp port ${typedPort}`;
  if (source?.provider === "PCAP") filter = source.filter ?? "";
  const promiscuous = source?.provider === "PCAP" ? source.promiscuous : draft.promiscuous;

  const facts = latest?.source;
  const access = permission(provider, status, run, error);
  const counters = healthCounters(live);
  const steps = healthSteps(status, { provider, filtered: filter !== "" }, point, error);
  const { skipped } = counters;

  const setup: Rows = [
    ["method", t("health.method"), t(`mode.${provider}`)],
    [
      "interface",
      t("health.interface"),
      name ?? t(direct ? "toolbar.allInterfaces" : "health.notChosen"),
    ],
    direct
      ? ["listen", t("health.listen"), `${address}:${port}`]
      : ["filter", t("health.filter"), filter || t("health.allUdp")],
    ...(direct
      ? []
      : ([
          ["promiscuous", t("health.promiscuous"), t(promiscuous ? "health.on" : "health.off")],
        ] as const)),
    [
      "linkType",
      t("health.linkType"),
      facts?.linkType ? t(`linkType.${facts.linkType}`) : direct ? t("health.payloadOnly") : NONE,
    ],
    [
      "snaplen",
      t("health.snaplen"),
      facts?.snaplen != null
        ? t("inspector.bytes", { count: count(facts.snaplen) })
        : direct
          ? t("health.payloadOnly")
          : NONE,
    ],
    ["clock", t("health.clock"), facts ? t(`clock.${facts.clock}`) : NONE],
    [
      "permission",
      t("health.permission"),
      t(`permission.${access}`),
      access === "REFUSED" ? "bad" : access === "GRANTED" ? "ok" : "",
    ],
  ];

  const counted = (name: "received" | "kernelDrops" | "queueDrops" | "evicted" | "omitted") => {
    const value = counters[name];
    const lost = (name === "kernelDrops" || name === "queueDrops") && !!value;
    return [name, t(`health.${name}`), counterText(value), lost ? "warn" : ""] as const;
  };

  return (
    <div data-testid="health">
      <div className="inspect-section">
        <div className="row">
          <h3>{t("health.title")}</h3>
          <span className={`pill ${statusTone[status]}`}>
            <i className="dot" /> {t(`capture.${status}`)}
          </span>
        </div>
        {steps.length > 0 && (
          <ol className="steps" data-testid="health-steps">
            {steps.map((step) => (
              <li key={step}>{t(`step.${step}`)}</li>
            ))}
          </ol>
        )}
        <Pairs rows={setup} id="health-setup" />
        <p className="tiny">{t(run ? "health.setupNote" : "health.draftNote")}</p>
      </div>
      <div className="inspect-section statement-fields one">
        <PointSelect />
      </div>
      <div className="inspect-section">
        <h3>{t("health.counters")}</h3>
        <Pairs
          rows={[counted("received"), counted("kernelDrops"), counted("queueDrops")]}
          id="health-drops"
        />
        {counters.kernelDrops === null && <p className="tiny">{t("health.kernelUnknown")}</p>}
      </div>
      <div className="inspect-section">
        <h3>{t("health.list")}</h3>
        <Pairs rows={[counted("evicted"), counted("omitted")]} id="health-list" />
        <p className="tiny">{t("health.listNote")}</p>
      </div>
      <div className="inspect-section">
        <h3>{t("health.skipped")}</h3>
        <Pairs
          rows={skipReasons.map((reason) => [
            reason,
            t(`skip.${reason}`),
            counterText(skipped && skipped[reason]),
          ])}
          id="health-skipped"
        />
        <p className="tiny">{t(direct ? "health.noFrames" : "health.skippedNote")}</p>
      </div>
    </div>
  );
}
