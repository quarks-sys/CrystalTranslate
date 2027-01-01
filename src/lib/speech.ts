const VOICES: Record<string, string> = {
  en: "en-US",
  "zh-Hans": "zh-CN",
  "zh-TW": "zh-TW",
  "zh-Hant": "zh-TW",
  "zh-HK": "zh-HK",
  ja: "ja-JP",
  ko: "ko-KR",
  fr: "fr-FR",
  de: "de-DE",
  es: "es-ES",
  pt: "pt-BR",
  it: "it-IT",
  ru: "ru-RU",
  vi: "vi-VN",
  th: "th-TH",
};

/** Reads text aloud with a voice of Windows. */
export function speak(text: string, lang: string) {
  if (!("speechSynthesis" in window)) return;
  window.speechSynthesis.cancel();
  const utterance = new SpeechSynthesisUtterance(text);
  utterance.lang = VOICES[lang] ?? lang;
  window.speechSynthesis.speak(utterance);
}
