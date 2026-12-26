import type {
  AdapterChangeError,
  CaptureCommandError,
  ListNicsError,
  RecordingCommandError,
  RelayCommandError,
  RouteCommandError,
  ScanCommandError,
  SecondaryAddressError,
  SnapshotCommandError,
} from "./api";
import type {
  ChangeFailure,
  GeneratorStopReason,
  ImportError,
  ProfileError,
  RelayStopReason,
  StorageError,
} from "./contracts";
import type { GeneratorUiError } from "./generator";
import { t } from "./i18n";
import type { ProfileFileError } from "./profileFiles";
import type { DraftError } from "./profiles";
import type { ReachError } from "./reach";

export function errorText(
  error: CaptureCommandError | ListNicsError | RecordingCommandError,
): string {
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
    case "NAME_TAKEN":
      return t("error.NAME_TAKEN", { file: error.file });
    case "STORE_IN_USE":
    case "UNSUPPORTED_VERSION":
    case "STORAGE_FULL":
    case "STORAGE_FAILED":
      return storageText(error);
    case "UNSUPPORTED_LINK_TYPE":
      return t("error.UNSUPPORTED_LINK_TYPE", { type: error.linkType });
    case "UNSUPPORTED_DIAGNOSIS":
      return t("error.UNSUPPORTED_DIAGNOSIS", { found: error.found });
    case "FILE_TOO_LARGE":
      return t("error.FILE_TOO_LARGE", { size: `${Math.round(error.maxBytes / 1024 / 1024)} MB` });
    default:
      return t(`error.${error.code}`);
  }
}

export function scanErrorText(error: ScanCommandError): string {
  switch (error.code) {
    case "IPC_FAILED":
    case "NOT_IN_DEMO":
      return errorText(error);
    case "ADAPTERS_UNAVAILABLE":
      return errorText(error.reason);
    case "INVALID_TARGETS":
      return error.reason.code === "TOO_MANY_ADDRESSES"
        ? t("scanError.TOO_MANY_ADDRESSES", { limit: error.reason.limit })
        : t(`scanError.${error.reason.code}`);
    case "INVALID_PORTS": {
      const { code, ...params } = error.reason;
      return t(`scanError.${code}`, params);
    }
    case "NOT_DIRECT":
      return t("scanError.NOT_DIRECT", { address: error.address });
    case "ROUTE_UNAVAILABLE":
    case "SOCKET_FAILED":
      return t(`scanError.${error.code}`, { os: error.osError ?? t("unknown") });
    default:
      return t(`scanError.${error.code}`);
  }
}

export function reachErrorText(error: ReachError): string {
  if (error.code === "PORT_NOT_A_NUMBER") return t("reachError.PORT_NOT_A_NUMBER", error);
  // A ping or port check takes no range.
  const range = error.code === "INVALID_TARGETS" && error.reason.code === "INVALID_RANGE";
  return range ? t("reachError.ONE_ADDRESS") : scanErrorText(error);
}

export function routeErrorText(error: RouteCommandError): string {
  switch (error.code) {
    case "INVALID_ADDRESS":
      return t("routeError.INVALID_ADDRESS");
    case "READ_FAILED":
      return t("routeError.READ_FAILED", { os: error.osError ?? t("unknown") });
    default:
      return errorText(error);
  }
}

export function snapshotErrorText(error: SnapshotCommandError): string {
  switch (error.code) {
    case "ADAPTERS_UNAVAILABLE":
      return errorText(error.reason);
    case "TOO_MANY_SNAPSHOTS":
      return t("snapshotError.TOO_MANY_SNAPSHOTS", { limit: error.limit });
    case "COMPARISON_NOT_FOUND":
    case "INVALID_SNAPSHOT_NAME":
    case "SNAPSHOT_NOT_FOUND":
      return t(`snapshotError.${error.code}`);
    default:
      return errorText(error);
  }
}

function invalidProfileText(error: ProfileError): string {
  switch (error.code) {
    case "INVALID_IPV4":
      return t(`profileError.INVALID_IPV4.${error.reason.code}`);
    case "INVALID_PORT":
    case "DUPLICATE_PORT":
      return t(`profileError.${error.code}`, { port: error.port });
    case "INVALID_RELAY":
      return t(`profileError.INVALID_RELAY.${error.field}`);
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
    case "NOT_IN_DEMO":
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

export function profileFileErrorText(error: ProfileFileError): string {
  switch (error.code) {
    case "FILE_GONE":
      return t("profileFiles.FILE_GONE");
    case "INVALID_PROFILE":
    case "PROFILE_NOT_FOUND":
    case "TOO_MANY_PROFILES":
    case "IMPORT_REJECTED":
      return profileErrorText(error);
    default:
      return errorText(error);
  }
}

export function storageText(error: StorageError): string {
  switch (error.code) {
    case "UNSUPPORTED_VERSION":
      return t("storageError.UNSUPPORTED_VERSION", { found: error.found });
    case "STORAGE_FAILED":
      return t("storageError.STORAGE_FAILED", { os: error.osError ?? t("unknown") });
    default:
      return t(`storageError.${error.code}`);
  }
}

export function failureText(failure: ChangeFailure): string {
  switch (failure.code) {
    case "REFUSED":
      return t(`refusal.${failure.reason}`);
    case "WRITE_FAILED":
      return t("changeFailure.WRITE_FAILED", { os: failure.osError ?? t("unknown") });
    case "STATE_UNAVAILABLE":
      return errorText(failure.reason);
    default:
      return t(`changeFailure.${failure.code}`);
  }
}

export function relayErrorText(error: RelayCommandError): string {
  switch (error.code) {
    case "IPC_FAILED":
    case "NOT_IN_DEMO":
      return errorText(error);
    case "ADAPTERS_UNAVAILABLE":
      return errorText(error.reason);
    case "INVALID_ADDRESS":
    case "NOT_UNICAST":
      return t(`relayError.${error.code}`, { field: t(`relayField.${error.field}`) });
    case "OWN_ADDRESS":
      return t("relayError.OWN_ADDRESS", {
        field: t(`relayField.${error.field}`),
        name: error.interface,
      });
    case "ADDRESS_NOT_LOCAL":
    case "AMBIGUOUS_ADDRESS":
      return t(`relayError.${error.code}`, { address: error.address });
    case "ADAPTER_UNSUITABLE":
    case "LINK_DOWN":
    case "SUBNET_UNKNOWN":
      return t(`relayError.${error.code}`, { name: error.interface });
    case "ROUTE_UNAVAILABLE":
    case "SOCKET_FAILED":
      return t(`relayError.${error.code}`, { os: error.osError ?? t("unknown") });
    default:
      return t(`relayError.${error.code}`);
  }
}

export const relayStopText = (reason: RelayStopReason): string =>
  reason.code === "PATH_LOST"
    ? t("relayStop.PATH_LOST", { reason: relayErrorText(reason.error) })
    : t(`relayStop.${reason.code}`);

/** The path follows the rules of a relay, but some of its texts speak of one. */
export function generatorErrorText(error: GeneratorUiError): string {
  switch (error.code) {
    case "NOT_A_NUMBER":
    case "VALUE_OUT_OF_RANGE":
      return t(`generatorError.${error.code}`, { field: t(`signal.${error.field}`) });
    case "OWN_ADDRESS":
      return t("generatorError.OWN_ADDRESS", { name: error.interface });
    case "RELAY_RUNNING":
    case "INVALID_RATE":
    case "INVALID_DURATION":
    case "INVALID_PERIOD":
    case "NOT_UNICAST":
    case "OUTSIDE_SUBNET":
    case "PLAN_REQUIRED":
    case "PLAN_EXPIRED":
    case "PATH_CHANGED":
    case "ALREADY_RUNNING":
    case "WORKER_FAILED":
      return t(`generatorError.${error.code}`);
    default:
      return relayErrorText(error);
  }
}

export function generatorStopText(reason: GeneratorStopReason): string {
  switch (reason.code) {
    case "PATH_LOST":
      return t("generatorStop.PATH_LOST", { reason: generatorErrorText(reason.error) });
    case "SEND_FAILED":
      return t("generatorStop.SEND_FAILED", { os: reason.osError ?? t("unknown") });
    default:
      return t(`generatorStop.${reason.code}`);
  }
}

export function secondaryErrorText(error: SecondaryAddressError): string {
  switch (error.code) {
    case "ADDRESS_IN_USE":
      return t("secondaryError.ADDRESS_IN_USE", { name: error.interface });
    case "NOT_OWNED":
      return t(`ownership.${error.ownership}`);
    case "NOT_CREATED":
      return t("secondaryError.NOT_CREATED", { os: error.osError ?? t("unknown") });
    case "WRITE_LOCKED":
    case "INVALID_TARGET":
    case "TARGET_OUTSIDE":
    case "ALREADY_ADDED":
    case "NOTHING_ADDED":
    case "STILL_OWNED":
    case "RELAY_RUNNING":
      return t(`secondaryError.${error.code}`);
    default:
      return changeErrorText(error);
  }
}

export function changeErrorText(error: AdapterChangeError): string {
  switch (error.code) {
    case "IPC_FAILED":
    case "NOT_IN_DEMO":
      return errorText(error);
    case "STATE_UNAVAILABLE":
      return errorText(error.reason);
    case "INVALID_ADDRESS":
      return t(`changeError.INVALID_ADDRESS.${error.reason.code}`);
    case "NOT_ETHERNET":
      return t(`lock.${error.kind}`);
    case "LINK_NOT_UP":
      return t("changeError.LINK_NOT_UP");
    case "AMBIGUOUS_SERVICE":
      return t("changeError.AMBIGUOUS_SERVICE", { count: error.enabled });
    case "SUBNET_OVERLAP":
      return t("changeError.SUBNET_OVERLAP", { name: error.interface });
    case "REFUSED":
      return t("changeError.REFUSED", { reason: t(`refusal.${error.reason}`) });
    case "SNAPSHOT_FAILED":
    case "RECORD_UNAVAILABLE":
      return t(`changeError.${error.code}`, { reason: storageText(error.reason) });
    default:
      return t(`changeError.${error.code}`);
  }
}
