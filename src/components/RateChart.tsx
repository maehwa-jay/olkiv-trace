import { useState } from "react";
import { useCapture, useView } from "../lib/capture";
import { rateLines, rateScale } from "../lib/chart";
import { t } from "../lib/i18n";
import { cameraLabel, streamId } from "../lib/packets";
import { useSize } from "../lib/size";

const ranges = [
  { seconds: 10, label: "10s" },
  { seconds: 60, label: "60s" },
  { seconds: 300, label: "5m" },
];
const TIME_STEPS = 6;
const LEFT = 35;
const RIGHT = 10;
const TOP = 8;
const BOTTOM = 24;

export function RateChart() {
  const { latest, rates } = useView();
  const focusedId = useCapture((state) => state.focusedStream);
  const [seconds, setSeconds] = useState(60);
  const [frame, { width, height }] = useSize<HTMLDivElement>();

  const streams = latest?.metrics.streams ?? [];
  const focused = streams.find((stream) => streamId(stream.key) === focusedId);
  const others = streams.filter((stream) => stream !== focused);

  const now = latest?.elapsedMs ?? 0;
  const from = now - seconds * 1000;
  const series = [...others, ...(focused ? [focused] : [])].map((stream) => ({
    id: streamId(stream.key),
    focused: stream === focused,
    lines: rateLines(rates, streamId(stream.key), from),
  }));
  const values = series.flatMap(({ lines }) => lines.flat().map(({ pps }) => pps));
  const scale = rateScale(Math.max(0, ...values));

  const right = width - RIGHT;
  const bottom = height - BOTTOM;
  const x = (atMs: number) => LEFT + ((atMs - from) / (seconds * 1000)) * (right - LEFT);
  const y = (pps: number) => bottom - (pps / scale.max) * (bottom - TOP);
  const end = series.at(-1)?.focused ? series.at(-1)!.lines.at(-1)?.at(-1) : undefined;

  return (
    <section className="chartpanel">
      <div className="panelhead">
        <strong>{t("chart.title")}</strong>
        <div className="spacer" />
        <div className="legend">
          {focused && (
            <span>
              <i className="focused" />
              {cameraLabel(focused.key.cameraId)}
            </span>
          )}
          {others.length > 0 && (
            <span>
              <i className="other" />
              {others.length === 1
                ? cameraLabel(others[0]!.key.cameraId)
                : t("chart.others", { count: others.length })}
            </span>
          )}
          <span>pps</span>
        </div>
        <div className="segment" role="group" aria-label={t("chart.range")}>
          {ranges.map((range) => (
            <button
              key={range.seconds}
              type="button"
              className={range.seconds === seconds ? "on" : ""}
              aria-pressed={range.seconds === seconds}
              onClick={() => setSeconds(range.seconds)}
            >
              {range.label}
            </button>
          ))}
        </div>
      </div>
      <div className="chart" ref={frame}>
        {values.length === 0 ? (
          <div className="empty">{t("chart.empty")}</div>
        ) : (
          width > 0 && (
            <svg width={width} height={height} role="img" aria-label={t("chart.label")}>
              <defs>
                <linearGradient id="rate-fill" x1="0" y1="0" x2="0" y2="1">
                  <stop stopColor="#72e5be" stopOpacity=".14" />
                  <stop offset="1" stopColor="#72e5be" stopOpacity="0" />
                </linearGradient>
              </defs>
              {Array.from({ length: 6 }, (_, index) => index * scale.step).map((value) => (
                <g key={value}>
                  <line className="grid dashed" x1={LEFT} x2={right} y1={y(value)} y2={y(value)} />
                  <text x={LEFT - 8} y={y(value) + 3} textAnchor="end">
                    {Number(value.toPrecision(6))}
                  </text>
                </g>
              ))}
              {Array.from({ length: TIME_STEPS + 1 }, (_, index) => {
                const at = LEFT + (index * (right - LEFT)) / TIME_STEPS;
                const ago = (seconds * (TIME_STEPS - index)) / TIME_STEPS;
                return (
                  <g key={index}>
                    <line className="grid" x1={at} x2={at} y1={TOP} y2={bottom} />
                    <text
                      x={at}
                      y={bottom + 17}
                      textAnchor={index === 0 ? "start" : index === TIME_STEPS ? "end" : "middle"}
                    >
                      {index === TIME_STEPS ? t("chart.now") : `−${Number(ago.toFixed(1))}s`}
                    </text>
                  </g>
                );
              })}
              {series.map(({ id, focused, lines }) =>
                lines.map((line) => {
                  const points = line.map(({ atMs, pps }) => `${x(atMs)},${y(pps)}`).join(" ");
                  return (
                    <g key={`${id} ${line[0]!.atMs}`}>
                      {focused && (
                        <polygon
                          fill="url(#rate-fill)"
                          points={`${x(line[0]!.atMs)},${bottom} ${points} ${x(line.at(-1)!.atMs)},${bottom}`}
                        />
                      )}
                      <polyline className={focused ? "focused" : "other"} points={points} />
                    </g>
                  );
                }),
              )}
              {end && <circle className="end" cx={x(end.atMs)} cy={y(end.pps)} r="2.6" />}
            </svg>
          )
        )}
      </div>
    </section>
  );
}
