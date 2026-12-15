import en from "../locales/en.json";
import ko from "../locales/ko.json";

export type MessageKey = keyof typeof en;
export type Locale = "en" | "ko";

// The annotation makes a missing Korean key a type error.
const messages: Record<Locale, Record<MessageKey, string>> = { en, ko };

/** Replaces each `{name}` in the message with `params.name`. */
export function t(
  key: MessageKey,
  params: Record<string, string | number> = {},
  locale: Locale = "en",
): string {
  return messages[locale][key].replace(/\{(\w+)\}/g, (whole, name: string) =>
    String(params[name] ?? whole),
  );
}
