import { speedText } from "./adapters";
import type { Evidence } from "./contracts";
import { t } from "./i18n";
import type { Locale } from "./i18n";
import { clockTime, count } from "./packets";

const seconds = (ms: number) => (ms / 1000).toFixed(1);
/** Local time to the second. */
const clock = (unixMicros: number) => clockTime(unixMicros).slice(0, 8);

export function evidenceText(evidence: Evidence, locale?: Locale): string {
  const text = (params: Record<string, string | number> = {}) =>
    t(`diagnosis.${evidence.code}`, params, locale);
  switch (evidence.code) {
    case "LINK_UP": {
      const { name, speedBps } = evidence;
      const speed = speedBps === null ? t("unknown", {}, locale) : speedText(speedBps);
      return text({ name, speed });
    }
    case "ADAPTER_UNREADABLE":
    case "ADAPTER_ABSENT":
    case "LINK_DOWN":
    case "LINK_UNKNOWN":
    case "NO_ADDRESS":
      return text({ name: evidence.name });
    case "OFF_SUBNET":
      return text({ address: evidence.address, name: evidence.name });
    case "NOT_PROBED":
      return text({ address: evidence.address });
    case "REPLIED": {
      const { address, rttMs, unixMicros } = evidence;
      return text({ address, rtt: rttMs.toFixed(2), time: clock(unixMicros) });
    }
    case "ARP_ONLY":
    case "NO_REPLY":
      return text({ address: evidence.address, time: clock(evidence.unixMicros) });
    case "SEND_FAILED": {
      const { address, osError, unixMicros } = evidence;
      return text({ address, os: osError ?? t("unknown", {}, locale), time: clock(unixMicros) });
    }
    case "WAITING":
    case "UDP_NONE":
      return text({ listened: seconds(evidence.listenedMs) });
    case "UDP_RECEIVED":
    case "UDP_SILENT":
      return text({ packets: count(evidence.packets), age: seconds(evidence.ageMs) });
    case "VALID_D1": {
      const { packets, streams, ageMs } = evidence;
      return text({ packets: count(packets), streams, age: seconds(ageMs) });
    }
    case "D1_SILENT":
    case "D1_STOPPED":
      return text({ age: seconds(evidence.ageMs) });
    case "NO_VALID_D1":
      return text({ packets: count(evidence.packets) });
    case "CHECKSUM_ERRORS":
      return text({ count: count(evidence.count) });
    case "POINT_ELSEWHERE":
      return text({ point: t(`point.${evidence.point}`, {}, locale) });
    case "RELAYED_ON":
      return text({ destination: evidence.destination, sent: count(evidence.sent) });
    case "OPERATOR_CONFIRMED":
    case "OPERATOR_DENIED":
      return text({ time: clock(evidence.unixMillis * 1000) });
    default:
      return text();
  }
}
