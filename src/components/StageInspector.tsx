import type { StageStatus } from "../lib/contracts";
import { shownDiagnosis, useDiagnostics } from "../lib/diagnostics";
import { evidenceText } from "../lib/evidence";
import { t } from "../lib/i18n";
import { Icon } from "./Icon";
import type { IconName } from "./Icon";

const tones: Record<StageStatus, { icon: IconName; tone: string }> = {
  CONFIRMED: { icon: "check", tone: "ok" },
  FAILED: { icon: "alert", tone: "warn" },
  UNKNOWN: { icon: "info", tone: "neutral" },
};

/** The whole reasoning of one stage: evidence, its limit and what to do next. */
export function StageInspector() {
  const { diagnosis, viewing, selected } = useDiagnostics();
  const shown = shownDiagnosis({ viewing, diagnosis });
  const stage = selected ?? shown?.focus ?? "APPLICATION";
  const report = shown?.stages.find((report) => report.stage === stage);
  if (!report) {
    return (
      <aside className="inspector" aria-label={t("diagnosisInspector.title")}>
        <div className="inspect-head">
          <h2>{t("diagnosisInspector.title")}</h2>
        </div>
        <div className="inspect-section tiny">{t("diagnostics.reading")}</div>
      </aside>
    );
  }
  const { status, certainty, evidence, next } = report;
  const { icon, tone } = tones[status];
  return (
    <aside className="inspector" aria-label={t("diagnosisInspector.title")}>
      <div className="inspect-head">
        <div className="row">
          <h2>{t(`stage.${stage}`)}</h2>
          <span className={`pill ${tone}`}>
            <i className="dot" /> {t(`stageStatus.${stage}.${status}`)}
          </span>
        </div>
        <div className="tiny">
          {t("diagnostics.certainty")}: {t(`certainty.${certainty}`)}
        </div>
      </div>
      <div className="inspect-section">
        <h3>{t("diagnosisInspector.evidence")}</h3>
        {evidence.map((item, index) => (
          <div className="diagnosis" key={item.code}>
            <Icon name={index === 0 ? icon : "info"} className={index === 0 ? tone : "neutral"} />
            <span>{evidenceText(item)}</span>
          </div>
        ))}
      </div>
      <div className="inspect-section">
        <h3>{t("diagnosisInspector.limit")}</h3>
        <div className="diagnosis">
          <Icon name="info" className="neutral" />
          <span>{t(`stageLimit.${stage}`)}</span>
        </div>
      </div>
      <div className="inspect-section">
        <h3>{t("diagnosisInspector.next")}</h3>
        {next.length === 0 ? (
          <div className="tiny">{t("diagnosisInspector.nothing")}</div>
        ) : (
          <ol className="steps">
            {next.map((step) => (
              <li key={step}>{t(`step.${step}`)}</li>
            ))}
          </ol>
        )}
      </div>
    </aside>
  );
}
