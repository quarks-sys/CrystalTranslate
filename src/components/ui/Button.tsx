import React from "react";

export type ButtonVariant =
  | "primary"
  | "secondary"
  | "lavender"
  | "ghost"
  | "danger"
  | "success";

export type ButtonSize = "xs" | "sm" | "md";

interface ButtonProps extends React.ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  size?: ButtonSize;
  icon?: React.ReactNode;
}

const SIZE_CLASSES: Record<ButtonSize, string> = {
  xs: "h-7 px-2.5 text-[12px] gap-1.5",
  sm: "h-8 px-3 text-[12.5px] gap-1.5",
  md: "h-9 px-4 text-[13px] gap-1.5",
};

export const Button: React.FC<ButtonProps> = ({
  variant = "secondary",
  size = "sm",
  icon,
  children,
  className = "",
  style,
  disabled,
  ...rest
}) => {
  const variantStyles: Record<ButtonVariant, React.CSSProperties> = {
    primary: {
      background: "var(--accent-fill)",
      color: "var(--accent-btn-text)",
      border: "1px solid transparent",
      boxShadow: "0 4px 14px var(--accent-glow), inset 0 1px 0 rgba(255,255,255,0.22)",
    },
    secondary: {
      background: "color-mix(in srgb, var(--card-solid) 72%, transparent)",
      color: "var(--text)",
      border: "1px solid var(--line)",
      boxShadow: "var(--glass-inset)",
    },
    lavender: {
      background: "var(--lavender-soft)",
      color: "var(--lavender)",
      border: "1px solid color-mix(in srgb, var(--lavender) 22%, transparent)",
    },
    ghost: {
      background: "transparent",
      color: "var(--text2)",
      border: "1px solid transparent",
    },
    danger: {
      background: "var(--danger-soft)",
      color: "var(--danger)",
      border: "1px solid color-mix(in srgb, var(--danger) 24%, transparent)",
    },
    success: {
      background: "var(--success-soft)",
      color: "var(--success)",
      border: "1px solid color-mix(in srgb, var(--success) 24%, transparent)",
    },
  };

  return (
    <button
      type="button"
      disabled={disabled}
      className={`inline-flex items-center justify-center font-medium select-none cursor-pointer transition-all duration-150 hover:-translate-y-[0.5px] active:scale-[0.97] disabled:opacity-45 disabled:pointer-events-none ${SIZE_CLASSES[size]} ${
        variant === "ghost" ? "hover:bg-[var(--accent-soft)] hover:text-[var(--text)]" : ""
      } ${className}`}
      style={{
        borderRadius: "var(--r-btn)",
        ...variantStyles[variant],
        ...style,
      }}
      {...rest}
    >
      {icon && <span className="inline-flex shrink-0 items-center">{icon}</span>}
      {children && <span>{children}</span>}
    </button>
  );
};
