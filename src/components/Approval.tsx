import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { t } from "../lib/i18n";

interface ApprovalProps {
  /** On the clock of `Date.now()`. */
  expiresAt: number;
  /** Label of the button that starts sending. */
  action: string;
  onApprove: () => void;
  onDiscard: () => void;
  /** Exactly what would be sent, and where. */
  children: ReactNode;
}

/** Stands between a check and the first packet. */
export function Approval({ expiresAt, action, onApprove, onDiscard, children }: ApprovalProps) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 500);
    return () => window.clearInterval(timer);
  }, []);
  const seconds = Math.max(Math.ceil((expiresAt - now) / 1000), 0);

  return (
    <div className="approval" role="group" aria-label={t("approval.title")}>
      <strong>{t("approval.title")}</strong>
      {children}
      <div className="actions">
        <button
          type="button"
          className="toolbtn primary"
          disabled={seconds === 0}
          onClick={onApprove}
        >
          {action}
        </button>
        <button type="button" className="toolbtn" onClick={onDiscard}>
          {t("approval.discard")}
        </button>
        <span className={`tiny ${seconds === 0 ? "warn" : ""}`}>
          {seconds === 0 ? t("approval.expired") : t("approval.expires", { seconds })}
        </span>
      </div>
    </div>
  );
}
