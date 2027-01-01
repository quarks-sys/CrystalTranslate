import { TranslationResponse } from "./types";

/** Shown when the interface runs in a normal browser, where there is no backend. */
export function previewResponse(sourceText: string): TranslationResponse {
  const result = {
    engineId: "google",
    engineLabel: "Google 翻译",
    targetLang: "en",
    targetLabel: "英文",
    translatedText: "Select some text and press the key to see the translation.",
    latencyMs: 120,
    fromCache: false,
  };
  return {
    requestId: "preview",
    sourceText,
    detectedLang: "zh-Hans",
    detectedLabel: "简体中文",
    historyId: "preview",
    timestamp: Date.now(),
    results: [
      result,
      {
        ...result,
        engineId: "opencc",
        engineLabel: "本机简繁转换",
        targetLang: "zh-TW",
        targetLabel: "繁体中文（台湾）",
        translatedText: "選中文字，按一下快捷鍵就能看到譯文。",
        latencyMs: 1,
      },
    ],
  };
}
