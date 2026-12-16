import { useCapture } from "../lib/capture";
import { useChange } from "../lib/change";
import { useGenerator } from "../lib/generator";
import { t, useLocale } from "../lib/i18n";
import type { Locale } from "../lib/i18n";
import { isDemo, switchMode } from "../lib/mode";
import { isScanning, useNetwork } from "../lib/network";
import { runningReach, useReach } from "../lib/reach";
import { useSecondary } from "../lib/secondary";

/** Whether the page must stay, because something of the real system is under way. */
function useBusy(): boolean {
  const capturing = useCapture(({ run }) => run !== null && run.phase !== "ENDED");
  const scanning = useNetwork((state) => isScanning(state) || state.busy === "STARTING");
  const reaching = useReach((state) => runningReach(state) !== null || state.busy === "STARTING");
  const changing = useChange((state) => state.busy === "APPLYING");
  const adding = useSecondary((state) => state.busy === "APPLYING");
  const sending = useGenerator(
    ({ status, busy }) => status?.state === "RUNNING" || busy === "STARTING",
  );
  return !isDemo && (capturing || scanning || reaching || changing || adding || sending);
}

export function ModeSwitch() {
  const busy = useBusy();
  const { locale, setLocale } = useLocale();
  return (
    <div className="modes">
      {isDemo && (
        <strong className="demo-badge" data-testid="demo-badge" title={t("mode.simulatedNote")}>
          {t("mode.simulated")}
        </strong>
      )}
      <div className="segment" role="group" aria-label={t("mode.source")}>
        {[false, true].map((demo) => (
          <button
            key={String(demo)}
            type="button"
            className={demo === isDemo ? "on" : ""}
            aria-pressed={demo === isDemo}
            disabled={demo !== isDemo && busy}
            title={
              demo === isDemo ? undefined : t(busy ? "mode.busy" : demo ? "mode.toDemo" : "mode.toLive")
            }
            onClick={() => demo !== isDemo && switchMode()}
          >
            {t(demo ? "mode.demo" : "mode.live")}
          </button>
        ))}
      </div>
      <select
        className="control language"
        aria-label={t("mode.language")}
        value={locale}
        onChange={(event) => setLocale(event.target.value as Locale)}
      >
        <option value="en">English</option>
        <option value="ko">한국어</option>
      </select>
    </div>
  );
}
