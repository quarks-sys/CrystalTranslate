import React, { useState } from "react";

interface HotkeyInputProps {
  value: string;
  onChange: (next: string) => void;
  ariaLabel: string;
  disabled?: boolean;
  /** Returns why the shortcut can't be used, or null when it is fine. */
  validate?: (next: string) => string | null;
  /** Another program already uses the shortcut. */
  taken?: boolean;
}

/** Click, then press the keys. Esc cancels, Backspace or Delete turns the shortcut off. */
export const HotkeyInput: React.FC<HotkeyInputProps> = ({
  value,
  onChange,
  ariaLabel,
  disabled,
  validate,
  taken = false,
}) => {
  const [recording, setRecording] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Tab" && !e.ctrlKey && !e.altKey) return;
    e.preventDefault();
    e.stopPropagation();
    const bare = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey;
    if (bare && e.key === "Escape") {
      e.currentTarget.blur();
      return;
    }
    if (bare && (e.key === "Backspace" || e.key === "Delete")) {
      onChange("");
      e.currentTarget.blur();
      return;
    }
    if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return;

    const key = /^Key[A-Z]$/.test(e.code)
      ? e.code.slice(3)
      : /^Digit\d$/.test(e.code)
        ? e.code.slice(5)
        : /^F([1-9]|1\d|2[0-4])$/.test(e.code)
          ? e.code
          : null;
    if (!key || e.metaKey) {
      setProblem("请用字母、数字或 F1–F24");
      return;
    }
    if (!e.ctrlKey && !e.altKey && !/^F\d/.test(key)) {
      setProblem("请加上 Ctrl 或 Alt，避免影响打字");
      return;
    }
    const combo = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", key]
      .filter(Boolean)
      .join("+");
    const reason = validate?.(combo) ?? null;
    if (reason) {
      setProblem(reason);
      return;
    }
    onChange(combo);
    e.currentTarget.blur();
  };

  return (
    <div className="space-y-1">
      <input
        type="text"
        readOnly
        aria-label={ariaLabel}
        disabled={disabled}
        value={recording ? "" : value}
        placeholder={recording ? "请按下快捷键…" : "未设置"}
        onFocus={() => {
          setRecording(true);
          setProblem(null);
        }}
        onBlur={() => {
          setRecording(false);
          setProblem(null);
        }}
        onKeyDown={onKeyDown}
        className="crystal-input font-mono cursor-pointer"
      />
      {(problem || (taken && !recording)) && (
        <p className="type-caption" role="alert" style={{ color: "var(--danger)" }}>
          {problem ?? "已被其他软件占用，请换一个"}
        </p>
      )}
    </div>
  );
};
