import React from "react";

interface SwitchProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  size?: "sm" | "md";
  ariaLabel?: string;
}

export const Switch: React.FC<SwitchProps> = ({
  checked,
  onChange,
  disabled = false,
  size = "md",
  ariaLabel,
}) => {
  const dims =
    size === "sm"
      ? { w: 34, h: 19, knob: 15, tx: 15 }
      : { w: 40, h: 22, knob: 18, tx: 18 };

  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className="relative inline-flex shrink-0 items-center cursor-pointer transition-all duration-200 disabled:opacity-45 disabled:pointer-events-none"
      style={{
        width: dims.w,
        height: dims.h,
        borderRadius: 9999,
        padding: 2,
        background: checked
          ? "var(--accent-fill)"
          : "color-mix(in srgb, var(--text3) 26%, transparent)",
        boxShadow: checked
          ? "none"
          : "inset 0 1px 2px rgba(0,0,0,0.08)",
      }}
    >
      <span
        className="block transition-transform duration-200"
        style={{
          width: dims.knob,
          height: dims.knob,
          borderRadius: 9999,
          background: "#ffffff",
          boxShadow: "0 1px 3px rgba(0,0,0,0.22)",
          transform: checked ? `translateX(${dims.tx}px)` : "translateX(0px)",
        }}
      />
    </button>
  );
};
