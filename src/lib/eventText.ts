import type { TraceEvent } from "./contracts";
import { t } from "./i18n";

/** One line for an event. It says what changed, never why. */
export function eventText(event: TraceEvent): string {
  switch (event.code) {
    case "CAPTURE_STARTED":
      return t("event.CAPTURE_STARTED", {
        provider: t(`mode.${event.provider}`),
        name: event.interface ?? t("event.anyInterface"),
      });
    case "D1_ERRORS":
      return t("event.D1_ERRORS", { count: event.count.toLocaleString("en-US") });
    case "ADAPTER_LOST":
    case "ADAPTER_BACK":
      return t(`event.${event.code}`, { name: event.name });
    case "CAPTURE_FAILED":
    case "START_REFUSED":
      return t(`event.${event.code}`, { error: event.error });
    case "PING_REPLIED":
      return t("event.PING_REPLIED", { address: event.address, rtt: event.rttMs.toFixed(2) });
    case "PING_NO_REPLY":
      return t("event.PING_NO_REPLY", { address: event.address });
    case "PING_SEND_FAILED":
      return t("event.PING_SEND_FAILED", {
        address: event.address,
        os: event.osError ?? t("unknown"),
      });
    case "TCP_PORT":
      return t("event.TCP_PORT", {
        address: event.address,
        port: event.port,
        outcome: t(`portStatus.${event.outcome}`),
      });
    default:
      return t(`event.${event.code}`);
  }
}
