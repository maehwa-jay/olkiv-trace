import { expect, test } from "vitest";
import en from "../locales/en.json";
import ko from "../locales/ko.json";

const keys = Object.keys(en) as (keyof typeof en)[];

/** Names, signs and abbreviations that are the same in both languages. */
const same = [
  "adapterKind.VPN",
  "adapterKind.WIFI",
  "diagnostics.number",
  "kind.D1",
  "kind.OTHER",
  "linkType.RAW_IP",
  "method.DHCP",
  "mode.DIRECT_UDP",
  "mode.demo",
  "mode.live",
  "sessions.labelPlaceholder",
  "settings.macos",
  "skip.ipv6",
  "snapshotMethod.DHCP",
  "table.freed",
  "table.number",
];

test("every text is translated, except names", () => {
  expect(Object.keys(ko).sort()).toEqual([...keys].sort());
  expect(keys.filter((key) => en[key] === ko[key]).sort()).toEqual(same);
  expect(keys.filter((key) => !ko[key].trim())).toEqual([]);
});

test("a translation has the same values in it", () => {
  const values = (text: string) => [...new Set(text.match(/\{\w+\}/g))].sort();
  for (const key of keys) expect(values(ko[key]), key).toEqual(values(en[key]));
});
