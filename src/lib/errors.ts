import type { CaptureCommandError, ListNicsError, ScanCommandError } from "./api";
import type { ImportError, ProfileError } from "./contracts";
import { t } from "./i18n";
import type { DraftError } from "./profiles";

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

export function scanErrorText(error: ScanCommandError): string {
  switch (error.code) {
    case "IPC_FAILED":
    case "ADAPTERS_UNAVAILABLE":
      return errorText(error.code === "IPC_FAILED" ? error : error.reason);
    case "INVALID_TARGETS":
      return error.reason.code === "TOO_MANY_ADDRESSES"
        ? t("scanError.TOO_MANY_ADDRESSES", { limit: error.reason.limit })
        : t(`scanError.${error.reason.code}`);
    case "NOT_DIRECT":
      return t("scanError.NOT_DIRECT", { address: error.address });
    case "ROUTE_UNAVAILABLE":
    case "SOCKET_FAILED":
      return t(`scanError.${error.code}`, { os: error.osError ?? t("unknown") });
    default:
      return t(`scanError.${error.code}`);
  }
}

function invalidProfileText(error: ProfileError): string {
  switch (error.code) {
    case "INVALID_IPV4":
      return t(`profileError.INVALID_IPV4.${error.reason.code}`);
    case "INVALID_PORT":
    case "DUPLICATE_PORT":
      return t(`profileError.${error.code}`, { port: error.port });
    case "INVALID_ALIAS":
    case "DUPLICATE_ALIAS":
      return t(`profileError.${error.code}`, { number: error.index + 1 });
    default:
      return t(`profileError.${error.code}`);
  }
}

function importErrorText(error: ImportError): string {
  switch (error.code) {
    case "INVALID_PROFILE":
      return t("profileError.import.INVALID_PROFILE", {
        number: error.index + 1,
        reason: invalidProfileText(error.reason),
      });
    case "UNSUPPORTED_VERSION":
      return t("profileError.UNSUPPORTED_VERSION", { found: error.found });
    default:
      return t(`profileError.import.${error.code}`);
  }
}

export function profileErrorText(error: DraftError): string {
  switch (error.code) {
    case "IPC_FAILED":
      return errorText(error);
    case "INVALID_PROFILE":
      return invalidProfileText(error.reason);
    case "IMPORT_REJECTED":
      return importErrorText(error.reason);
    case "PORT_NOT_A_NUMBER":
      return t("profileError.PORT_NOT_A_NUMBER", { text: error.text });
    case "UNSUPPORTED_VERSION":
      return t("profileError.UNSUPPORTED_VERSION", { found: error.found });
    case "STORAGE_FAILED":
      return t("profileError.STORAGE_FAILED", { os: error.osError ?? t("unknown") });
    default:
      return t(`profileError.${error.code}`);
  }
}
