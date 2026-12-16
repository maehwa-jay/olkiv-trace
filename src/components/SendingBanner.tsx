import { generatorErrorText } from "../lib/errors";
import { useGenerator, useRunningSignal } from "../lib/generator";
import { t } from "../lib/i18n";
import { count } from "../lib/packets";

/** On every screen for as long as this Mac sends a test signal. */
export function SendingBanner() {
  const signal = useRunningSignal();
  const { stop, busy, error } = useGenerator();
  if (!signal) return null;
  const { destination } = signal.path;
  return (
    <div className="sending" data-testid="sending" title={error ? generatorErrorText(error) : undefined}>
      <i className="dot" />
      <strong>{t("generator.sending")}</strong>
      <span className="mono">
        {t("generator.banner", { destination, count: count(signal.sent) })}
      </span>
      <button
        type="button"
        className="toolbtn"
        disabled={busy !== null}
        onClick={() => void stop()}
      >
        {t("generator.stop")}
      </button>
    </div>
  );
}
