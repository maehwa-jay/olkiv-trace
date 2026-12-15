import type { D1Frame } from "../lib/contracts";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";

const U24_MAX = 0xff_ffff;
const NONE = "—";

/** Six axes and the raw lens values. Without a frame every value is a dash. */
export function Pose({ frame }: { frame: D1Frame | null }) {
  const values = [
    { label: "X / mm", value: frame?.xMm, axis: "x" },
    { label: "Y / mm", value: frame?.yMm, axis: "y" },
    { label: "Z / mm", value: frame?.zMm, axis: "z" },
    { label: "PAN / °", value: frame?.panDeg },
    { label: "TILT / °", value: frame?.tiltDeg },
    { label: "ROLL / °", value: frame?.rollDeg },
  ];
  const lens = [
    { label: t("inspector.zoom"), value: frame?.zoomRaw },
    { label: t("inspector.focus"), value: frame?.focusRaw },
  ];
  return (
    <>
      <div className="posegrid">
        {values.map(({ label, value, axis = "" }) => (
          <div className="pose" key={label}>
            <span className={axis}>{label}</span>
            <strong>{value?.toFixed(3) ?? NONE}</strong>
          </div>
        ))}
      </div>
      {lens.map(({ label, value }) => (
        <div className="lens-row" key={label} title={t("inspector.rawScale")}>
          <span className="lens-label">{label}</span>
          <svg className="bar" aria-hidden="true">
            <rect width={`${((value ?? 0) / U24_MAX) * 100}%`} height="4" />
          </svg>
          <span>{value === undefined ? NONE : count(value)}</span>
        </div>
      ))}
    </>
  );
}
