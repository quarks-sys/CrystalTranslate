import React, { useEffect, useRef, useState } from "react";
import { AppConfig } from "../../lib/types";
import { canTapHoldKey, formatHoldKeyLabel } from "../../lib/defaults";
import { onPractice, setPracticeActive } from "../../lib/tauriApi";
import { Button } from "../ui/Button";
import { WaitingLight } from "../ui/WaitingLight";

const SENTENCE = "今天天气很好，我们一起去公园散步吧。";

type Status = { stage: "idle" | "working" | "done" } | { stage: "failed"; message: string };

interface PracticeBoxProps {
  config: AppConfig;
  /** The real trigger worked on the practice sentence. */
  onLearned: () => void;
  onClose: () => void;
}

/** How to trigger with the current settings, or null when every way is switched off. */
function triggerStep({ trigger }: AppConfig): string | null {
  const key = formatHoldKeyLabel(trigger.holdKey);
  if (trigger.tapHoldKeyTranslate && canTapHoldKey(trigger.holdKey)) {
    return `用鼠标拖动选中下面这句话，松开鼠标，再按一下 ${key}`;
  }
  if (trigger.enableDragSelect) return `按住 ${key} 不放，用鼠标拖动选中下面这句话，再松开`;
  return null;
}

export const PracticeBox: React.FC<PracticeBoxProps> = ({ config, onLearned, onClose }) => {
  const [status, setStatus] = useState<Status>({ stage: "idle" });
  const textRef = useRef<HTMLTextAreaElement>(null);
  const learnedRef = useRef(onLearned);
  learnedRef.current = onLearned;

  useEffect(() => {
    const unlisten = onPractice(({ stage, message }) => {
      setStatus(stage === "failed" ? { stage, message } : { stage });
      if (stage === "done") learnedRef.current();
    });
    return () => {
      unlisten.then((u) => u()).catch(() => {});
      void setPracticeActive(false).catch(() => {});
    };
  }, []);

  const { enabled, directReplace, undoHotkey } = config.trigger;
  const step = triggerStep(config);
  const usesInternet = !["ollama", "opencc"].includes(config.engines.primaryEngine);

  const reset = () => {
    if (textRef.current) textRef.current.value = SENTENCE;
    setStatus({ stage: "idle" });
  };

  return (
    <section className="crystal-surface p-5 space-y-3">
      <div>
        <h2 className="type-section-title">练习一次</h2>
        <p className="type-body mt-1">
          {!enabled
            ? "划词翻译已暂停，先打开上面的开关"
            : step ?? "触发方式都关掉了，请到「高级设置 → 划词与语言」里打开一种"}
        </p>
      </div>

      {/* Uncontrolled, so Ctrl+Z works here exactly as it does in other programs */}
      <div className="relative">
        <textarea
          ref={textRef}
          defaultValue={SENTENCE}
          rows={2}
          spellCheck={false}
          aria-label="练习句子"
          disabled={!enabled || !step}
          onFocus={() => void setPracticeActive(true).catch(() => {})}
          onBlur={() => void setPracticeActive(false).catch(() => {})}
          className="block crystal-input selectable-text resize-none disabled:opacity-45"
          style={{ padding: 16, fontSize: 16, lineHeight: 1.6 }}
        />
        <WaitingLight
          active={status.stage === "working"}
          radius="var(--r-input)"
          appearance={config.appearance}
        />
      </div>

      <div className="flex items-center justify-between gap-4 min-h-8">
        <p className="type-caption" role="status">
          {status.stage === "working" && "正在翻译…"}
          {status.stage === "failed" && (
            <span style={{ color: "var(--danger)" }}>{status.message}</span>
          )}
          {status.stage === "done" && (
            <span style={{ color: "var(--success)" }}>
              学会了！在微信、浏览器、Word 里也这样用。
              {directReplace && undoHotkey && `按 ${undoHotkey} 可以变回原文。`}
            </span>
          )}
          {status.stage === "idle" &&
            usesInternet &&
            "翻译时，选中的文字会发到网上的翻译服务。请不要翻译密码等机密内容。"}
        </p>
        <div className="flex items-center gap-2 shrink-0">
          {status.stage !== "idle" && status.stage !== "working" && (
            <Button size="sm" variant="ghost" onClick={reset}>
              再试一次
            </Button>
          )}
          <Button size="sm" variant={status.stage === "done" ? "primary" : "ghost"} onClick={onClose}>
            {status.stage === "done" ? "完成" : config.general.onboarded ? "收起" : "跳过"}
          </Button>
        </div>
      </div>
    </section>
  );
};
