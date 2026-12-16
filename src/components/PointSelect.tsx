import { useCapture } from "../lib/capture";
import type { CapturePoint } from "../lib/contracts";
import { currentStatements, useDiagnostics } from "../lib/diagnostics";
import { t } from "../lib/i18n";

const points: CapturePoint[] = ["SWITCH_PORT", "MIRROR_PORT", "TAP", "SENDER_HOST", "RECEIVER_HOST"];

/** The point stated by the user, while it still applies to this capture. */
export function usePoint(): CapturePoint | null {
  const { point, application } = useDiagnostics();
  const { run, draft } = useCapture();
  return currentStatements({ point, application }, { run, draft }).point;
}

/** Where the capture observes. Only the user can know it. */
export function PointSelect() {
  const value = usePoint();
  const statePoint = useDiagnostics((state) => state.statePoint);
  return (
    <label>
      {t("diagnostics.point")}
      <select
        className="control"
        value={value ?? ""}
        onChange={(event) => void statePoint((event.target.value || null) as CapturePoint | null)}
      >
        <option value="">{t("diagnostics.pointNotStated")}</option>
        {points.map((point) => (
          <option key={point} value={point}>
            {t(`point.${point}`)}
          </option>
        ))}
      </select>
      <span>{t("diagnostics.pointNote")}</span>
    </label>
  );
}
