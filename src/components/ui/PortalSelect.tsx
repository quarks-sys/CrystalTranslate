import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { Check, ChevronDown } from "lucide-react";

export interface SelectOption<T extends string = string> {
  value: T;
  label: string;
  description?: string;
}

interface PortalSelectProps<T extends string = string> {
  value: T;
  options: SelectOption<T>[];
  onChange: (value: T) => void;
  placeholder?: string;
  className?: string;
  disabled?: boolean;
  compact?: boolean;
}

/**
 * Crystal UI Spec 6.2 · Portal Layering Iron Law
 * Always renders dropdown panel in document.body with fixed positioning,
 * z-[9999], high-readability frosted glass, and automatic viewport edge flipping.
 */
export function PortalSelect<T extends string = string>({
  value,
  options,
  onChange,
  placeholder = "请选择",
  className = "",
  disabled = false,
  compact = false,
}: PortalSelectProps<T>) {
  const [open, setOpen] = useState(false);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const [coords, setCoords] = useState<{
    top: number;
    left: number;
    width: number;
    flipUp: boolean;
    maxHeight: number;
  }>({ top: 0, left: 0, width: 200, flipUp: false, maxHeight: 280 });

  const selected = options.find((o) => o.value === value);

  const updatePosition = () => {
    const el = triggerRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const estimatedHeight = Math.min(280, options.length * 42 + 12);
    const spaceBelow = window.innerHeight - rect.bottom - 12;
    const spaceAbove = rect.top - 12;
    const flipUp = spaceBelow < estimatedHeight && spaceAbove > spaceBelow;
    const maxHeight = Math.max(120, Math.min(280, flipUp ? spaceAbove : spaceBelow));
    const width = Math.max(rect.width, 168);
    const left = Math.min(rect.left, window.innerWidth - width - 10);

    setCoords({
      top: flipUp ? rect.top - 6 : rect.bottom + 6,
      left: Math.max(10, left),
      width,
      flipUp,
      maxHeight,
    });
  };

  useLayoutEffect(() => {
    if (open) {
      updatePosition();
    }
  }, [open, options.length]);

  useEffect(() => {
    if (!open) return;
    const handleOutside = (e: MouseEvent) => {
      const target = e.target as Node;
      if (
        triggerRef.current?.contains(target) ||
        menuRef.current?.contains(target)
      ) {
        return;
      }
      setOpen(false);
    };
    const handleKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    const handleRelayout = () => updatePosition();

    window.addEventListener("mousedown", handleOutside, true);
    window.addEventListener("keydown", handleKey);
    window.addEventListener("resize", handleRelayout);
    window.addEventListener("scroll", handleRelayout, true);
    return () => {
      window.removeEventListener("mousedown", handleOutside, true);
      window.removeEventListener("keydown", handleKey);
      window.removeEventListener("resize", handleRelayout);
      window.removeEventListener("scroll", handleRelayout, true);
    };
  }, [open]);

  return (
    <>
      <button
        ref={triggerRef}
        type="button"
        disabled={disabled}
        onClick={() => setOpen((v) => !v)}
        className={`crystal-input inline-flex items-center justify-between gap-2 text-left cursor-pointer disabled:opacity-45 disabled:pointer-events-none ${
          compact ? "h-8 py-1 px-2.5 text-[12px]" : "h-9 py-1.5 px-3 text-[13px]"
        } ${className}`}
        style={{
          borderColor: open ? "var(--accent)" : undefined,
          boxShadow: open ? "0 0 0 3px var(--accent-ring)" : undefined,
        }}
      >
        <span className="truncate font-medium" style={{ color: selected ? "var(--text)" : "var(--text3)" }}>
          {selected?.label ?? placeholder}
        </span>
        <ChevronDown
          size={14}
          className={`shrink-0 transition-transform duration-150 ${open ? "rotate-180" : ""}`}
          style={{ color: "var(--text3)" }}
        />
      </button>

      {open &&
        createPortal(
          <div
            ref={menuRef}
            className="crystal-popover crystal-scroll fixed z-[9999] p-1.5 overflow-y-auto animate-card-in"
            style={{
              left: coords.left,
              width: coords.width,
              maxHeight: coords.maxHeight,
              ...(coords.flipUp
                ? { bottom: window.innerHeight - coords.top }
                : { top: coords.top }),
            }}
          >
            {options.map((opt) => {
              const active = opt.value === value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() => {
                    onChange(opt.value);
                    setOpen(false);
                  }}
                  className="w-full flex items-center justify-between gap-2 px-2.5 py-2 text-left cursor-pointer transition-colors"
                  style={{
                    borderRadius: "calc(var(--r-input) - 1px)",
                    background: active ? "var(--accent-soft)" : "transparent",
                    color: active ? "var(--accent-text)" : "var(--text)",
                  }}
                  onMouseEnter={(e) => {
                    if (!active) {
                      e.currentTarget.style.background =
                        "color-mix(in srgb, var(--text) 5%, transparent)";
                    }
                  }}
                  onMouseLeave={(e) => {
                    if (!active) {
                      e.currentTarget.style.background = "transparent";
                    }
                  }}
                >
                  <div className="min-w-0">
                    <div className="text-[12.5px] font-medium truncate">{opt.label}</div>
                    {opt.description && (
                      <div className="text-[11px] truncate mt-0.5" style={{ color: "var(--text3)" }}>
                        {opt.description}
                      </div>
                    )}
                  </div>
                  {active && <Check size={14} className="shrink-0" style={{ color: "var(--accent-text)" }} />}
                </button>
              );
            })}
          </div>,
          document.body
        )}
    </>
  );
}
