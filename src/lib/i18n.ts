import en from "../locales/en.json";
import ko from "../locales/ko.json";

export type MessageKey = keyof typeof en;
export type Locale = "en" | "ko";

// The annotation makes a missing Korean key a type error.
const messages: Record<Locale, Record<MessageKey, string>> = { en, ko };

export function t(key: MessageKey, locale: Locale = "en"): string {
  return messages[locale][key];
}
