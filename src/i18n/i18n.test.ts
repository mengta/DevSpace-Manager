import { describe, expect, it } from "vitest";
import { messages, useI18n, type Locale } from "@/i18n";

describe("i18n dictionaries", () => {
  const locales: Locale[] = ["zh", "en"];

  it("zh and en key sets are identical", () => {
    const zh = Object.keys(messages.zh).sort();
    const en = Object.keys(messages.en).sort();
    expect(en).toEqual(zh);
  });

  it("no empty values in either locale", () => {
    for (const l of locales) {
      for (const [key, value] of Object.entries(messages[l])) {
        expect(value.trim(), `messages.${l}.${key} must not be empty`).not.toBe("");
      }
    }
  });

  it("placeholders are consistent between locales", () => {
    for (const key of Object.keys(messages.zh)) {
      const extract = (s: string) => (s.match(/\{(\w+)\}/g) ?? []).sort().join(",");
      expect(extract(messages.en[key]), `placeholder mismatch in "${key}"`).toBe(
        extract(messages.zh[key])
      );
    }
  });

  it("t falls back to zh then the key itself", () => {
    const { t, setLocale } = useI18n();
    // The initial locale follows the (jsdom) navigator language; pin to zh.
    setLocale("zh");
    expect(t("nav.dashboard")).toBe(messages.zh["nav.dashboard"]);
    // A key missing from both locales is returned verbatim.
    expect(t("__missing_key__")).toBe("__missing_key__");
    setLocale("en");
    expect(t("nav.dashboard")).toBe(messages.en["nav.dashboard"]);
  });
});