import type { CaptureCommandError, ListNicsError } from "./api";
import { t } from "./i18n";

export function errorText(error: CaptureCommandError | ListNicsError): string {
  const os = "osError" in error ? (error.osError ?? t("unknown")) : "";
  switch (error.code) {
    case "BIND_FAILED":
      return t(`error.BIND_FAILED.${error.reason}`, { os });
    case "INTERFACE_NOT_FOUND":
    case "INTERFACE_DOWN":
      return t(`error.${error.code}`, { name: error.name });
    case "SOCKET_FAILED":
    case "FILE_UNREADABLE":
      return t(`error.${error.code}`, { os });
    case "FILTER_NAME_NOT_ALLOWED":
      return t("error.FILTER_INVALID", { detail: error.word });
    case "FILTER_INVALID":
    case "PCAP_FAILED":
    case "FILE_INVALID":
    case "IPC_FAILED":
      return t(`error.${error.code}`, { detail: error.detail });
    case "UNSUPPORTED_LINK_TYPE":
      return t("error.UNSUPPORTED_LINK_TYPE", { type: error.linkType });
    default:
      return t(`error.${error.code}`);
  }
}
