import { rateScale } from "../lib/chart";
import type { PingSample } from "../lib/contracts";
import { t } from "../lib/i18n";
import { useSize } from "../lib/size";

const TIME_STEPS = 6;
const LEFT = 42;
const RIGHT = 14;
const TOP = 8;
const BOTTOM = 24;
/** With more replies the dots would hide the line. */
const MAX_DOTS = 120;

const minutes = (seconds: number) =>
  `${Math.floor(seconds / 60)}:${String(Math.round(seconds % 60)).padStart(2, "0")}`;

type Reply = Extract<PingSample, { status: "REPLIED" }>;

/** Consecutive replies. A request without one breaks the line instead of drawing a value. */
export function replyRuns(samples: PingSample[]): Reply[][] {
  const runs: Reply[][] = [];
  let open = false;
  for (const sample of samples) {
    if (sample.status === "REPLIED") {
      if (!open) runs.push([]);
      runs.at(-1)!.push(sample);
    }
    open = sample.status === "REPLIED";
  }
  return runs;
}

export function PingChart({ samples }: { samples: PingSample[] }) {
  const [frame, { width, height }] = useSize<HTMLDivElement>();
  const runs = replyRuns(samples);
  const replies = runs.flat();
  const missing = samples.filter(
    ({ status }) => status === "NO_REPLY" || status === "SEND_FAILED",
  );
  const scale = rateScale(Math.max(0, ...replies.map(({ rttMs }) => rttMs)));
  // Whole minutes, so the picture does not move with each request.
  const span = Math.max(Math.ceil(((samples.at(-1)?.atMs ?? 0) + 1) / 60_000), 1) * 60;
  const right = width - RIGHT;
  const bottom = height - BOTTOM;
  const x = (atMs: number) => LEFT + (atMs / (span * 1000)) * (right - LEFT);
  const y = (ms: number) => bottom - (ms / scale.max) * (bottom - TOP);

  return (
    <div className="chart" ref={frame}>
      {replies.length + missing.length === 0 ? (
        <div className="empty">{t("ping.waiting")}</div>
      ) : (
        width > 0 && (
          <svg width={width} height={height} role="img" aria-label={t("ping.chart")}>
            {Array.from({ length: 6 }, (_, index) => index * scale.step).map((value) => (
              <g key={value}>
                <line className="grid dashed" x1={LEFT} x2={right} y1={y(value)} y2={y(value)} />
                <text x={LEFT - 8} y={y(value) + 3} textAnchor="end">
                  {Number(value.toPrecision(6))}
                </text>
              </g>
            ))}
            {Array.from({ length: TIME_STEPS + 1 }, (_, index) => {
              const seconds = (span * index) / TIME_STEPS;
              const at = x(seconds * 1000);
              return (
                <g key={index}>
                  <line className="grid" x1={at} x2={at} y1={TOP} y2={bottom} />
                  <text x={at} y={bottom + 17} textAnchor="middle">
                    {minutes(seconds)}
                  </text>
                </g>
              );
            })}
            {missing.map(({ atMs, status }) => (
              <line
                key={atMs}
                className={status === "NO_REPLY" ? "no-reply" : "not-sent"}
                x1={x(atMs)}
                x2={x(atMs)}
                y1={bottom - 12}
                y2={bottom}
              />
            ))}
            {runs.map((run) => (
              <polyline
                key={run[0]!.atMs}
                className="focused"
                points={run.map(({ atMs, rttMs }) => `${x(atMs)},${y(rttMs)}`).join(" ")}
              />
            ))}
            {/* A single reply between two missing ones has no line. */}
            {(replies.length <= MAX_DOTS
              ? replies
              : runs.filter((run) => run.length === 1).flat()
            ).map(({ atMs, rttMs }) => (
              <circle key={atMs} className="end" cx={x(atMs)} cy={y(rttMs)} r="2" />
            ))}
          </svg>
        )
      )}
    </div>
  );
}
