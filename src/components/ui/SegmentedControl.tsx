import React from "react";

export interface SegmentOption<T extends string = string> {
  value: T;
  label: string;
  icon?: React.ReactNode;
}

interface SegmentedControlProps<T extends string = string> {
  value: T;
  options: SegmentOption<T>[];
  onChange: (value: T) => void;
  size?: "xs" | "sm" | "md";
  fullWidth?: boolean;
}

/**
 * Crystal UI Spec 6.2 · Segmented Control
 * Soft recessed trough + floating monochrome card thumb + subtle shadow.
 */
export function SegmentedControl<T extends string = string>({
  value,
  options,
  onChange,
  size = "sm",
  fullWidth = false,
}: SegmentedControlProps<T>) {
  const padClass =
    size === "xs"
      ? "px-2 py-1 text-[12px]"
      : size === "sm"
      ? "px-3 py-1.5 text-[13px]"
      : "px-3.5 py-2 text-[13px]";

  return (
    <div
      className={`inline-flex items-center p-1 gap-0.5 ${fullWidth ? "w-full" : ""}`}
      style={{
        borderRadius: "var(--r-btn)",
        background: "color-mix(in srgb, var(--text) 5.5%, transparent)",
        border: "1px solid var(--line-subtle)",
      }}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            aria-pressed={active}
            onClick={() => onChange(opt.value)}
            className={`inline-flex items-center justify-center gap-1.5 font-medium cursor-pointer transition-all duration-150 ${
              fullWidth ? "flex-1" : ""
            } ${padClass}`}
            style={{
              borderRadius: "calc(var(--r-btn) - 2px)",
              background: active ? "var(--thumb)" : "transparent",
              color: active ? "var(--text)" : "var(--text2)",
              boxShadow: active
                ? "0 1px 2px rgba(0, 0, 0, 0.1)"
                : "none",
            }}
          >
            {opt.icon && <span className="inline-flex shrink-0">{opt.icon}</span>}
            <span className="truncate">{opt.label}</span>
          </button>
        );
      })}
    </div>
  );
}
