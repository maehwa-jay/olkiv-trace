import type { Adapter, Ipv4Method } from "./contracts";

/** Follows the hardware where possible, so a name that another adapter takes over is not mixed up. */
export const adapterId = (adapter: Adapter): string =>
  adapter.fingerprint ?? adapter.bsdName ?? adapter.services[0]?.id ?? "";

/** The name of the macOS service, or of the hardware. */
export const adapterTitle = (adapter: Adapter): string | null =>
  adapter.services.find((service) => service.name)?.name ?? adapter.hardwareName;

export const adapterLabel = (adapter: Adapter): string =>
  [adapter.bsdName, adapterTitle(adapter)].filter(Boolean).join(" · ");

/** False for interfaces that macOS creates for itself. */
export const isUserAdapter = ({ services, ipv4 }: Adapter): boolean =>
  services.length > 0 || ipv4.length > 0;

/** The saved methods of the enabled services, each once. */
export const ipv4Methods = (adapter: Adapter): Ipv4Method[] => [
  ...new Set(adapter.services.filter(({ enabled }) => enabled).map(({ ipv4Method }) => ipv4Method)),
];

export function speedText(bps: number | null): string {
  if (bps === null) return "—";
  return bps >= 1e9 ? `${bps / 1e9} Gbps` : `${bps / 1e6} Mbps`;
}

/** The mask of a prefix from 0 to 32. */
export const maskOf = (prefix: number): string =>
  [0, 8, 16, 24]
    .map((from) => 256 - 2 ** (8 - Math.min(Math.max(prefix - from, 0), 8)))
    .join(".");

const toNumber = (address: string): number =>
  address.split(".").reduce((value, part) => value * 256 + Number(part), 0);

export const byAddress = (a: string, b: string): number => toNumber(a) - toNumber(b);

/** Joins neighbouring addresses of a sorted list: `["2.0.0.1–2.0.0.9", "2.0.0.11"]`. */
export function addressRuns(addresses: readonly string[]): string[] {
  const runs: [first: string, last: string][] = [];
  for (const address of addresses) {
    const run = runs.at(-1);
    if (run && toNumber(address) === toNumber(run[1]) + 1) run[1] = address;
    else runs.push([address, address]);
  }
  return runs.map(([first, last]) => (first === last ? first : `${first}–${last}`));
}
