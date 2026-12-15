import { create } from "zustand";
import en from "../locales/en.json";
import ko from "../locales/ko.json";

export type MessageKey = keyof typeof en;
export type Locale = "en" | "ko";

// The annotation makes a missing Korean key a type error.
const messages: Record<Locale, Record<MessageKey, string>> = { en, ko };

const STORAGE_KEY = "trace.locale";

function storedLocale(): Locale {
  try {
    return localStorage.getItem(STORAGE_KEY) === "ko" ? "ko" : "en";
  } catch (error) {
    console.error("the stored language is not readable", error);
    return "en";
  }
}

interface LocaleStore {
  locale: Locale;
  setLocale(locale: Locale): void;
}

/** `App` follows it, and draws every component again with the new texts. */
export const useLocale = create<LocaleStore>()((set) => ({
  locale: storedLocale(),
  setLocale(locale) {
    set({ locale });
    try {
      localStorage.setItem(STORAGE_KEY, locale);
    } catch (error) {
      console.error("the language was not stored", error);
    }
  },
}));

/** Replaces each `{name}` in the message with `params.name`. */
export function t(
  key: MessageKey,
  params: Record<string, string | number> = {},
  locale: Locale = useLocale.getState().locale,
): string {
  return messages[locale][key].replace(/\{(\w+)\}/g, (whole, name: string) =>
    String(params[name] ?? whole),
  );
}
