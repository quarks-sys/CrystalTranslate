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
      className="relative inline-flex shrink-0 items-center cursor-pointer transition-all duration-200 focus:outline-none disabled:opacity-45 disabled:pointer-events-none"
      style={{
        width: dims.w,
        height: dims.h,
        borderRadius: 9999,
        padding: 2,
        background: checked
          ? "var(--accent-fill)"
          : "color-mix(in srgb, var(--text3) 26%, transparent)",
        boxShadow: checked
          ? "0 2px 8px var(--accent-glow), inset 0 1px 0 rgba(255,255,255,0.22)"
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

interface SettingToggleRowProps {
  icon: React.ReactNode;
  title: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  tone?: "accent" | "success" | "lavender" | "warning";
  badge?: string;
}

export const SettingToggleRow: React.FC<SettingToggleRowProps> = ({
  icon,
  title,
  description,
  checked,
  onChange,
  tone = "accent",
  badge,
}) => {
  const toneStyle: Record<string, { bg: string; color: string }> = {
    accent: { bg: "var(--accent-soft)", color: "var(--accent-text)" },
    success: { bg: "var(--success-soft)", color: "var(--success)" },
    lavender: { bg: "var(--lavender-soft)", color: "var(--lavender)" },
    warning: { bg: "var(--warning-soft)", color: "var(--warning)" },
  };

  return (
    <div
      className="flex items-center justify-between gap-4 py-3 px-1 transition-colors"
      style={{ borderBottom: "1px solid var(--line-subtle)" }}
    >
      <div className="flex items-center gap-3 min-w-0">
        <div
          className="w-8 h-8 rounded-xl flex items-center justify-center shrink-0"
          style={{
            background: toneStyle[tone].bg,
            color: toneStyle[tone].color,
          }}
        >
          {icon}
        </div>
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <span className="type-label">{title}</span>
            {badge && (
              <span
                className="text-[11px] font-medium px-1.5 py-0.5"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "var(--accent-soft)",
                  color: "var(--accent-text)",
                }}
              >
                {badge}
              </span>
            )}
          </div>
          {description && <p className="type-caption mt-0.5">{description}</p>}
        </div>
      </div>
      <Switch checked={checked} onChange={onChange} ariaLabel={title} />
    </div>
  );
};
