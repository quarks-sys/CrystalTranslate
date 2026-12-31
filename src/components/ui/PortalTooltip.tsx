import React, { useRef, useState } from "react";
import { createPortal } from "react-dom";

interface PortalTooltipProps {
  content: string;
  enabled?: boolean;
  side?: "right" | "top" | "bottom";
  fullWidth?: boolean;
  children: React.ReactNode;
}

export const PortalTooltip: React.FC<PortalTooltipProps> = ({
  content,
  enabled = true,
  side = "right",
  fullWidth = false,
  children,
}) => {
  const hostRef = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);
  const [pos, setPos] = useState({ top: 0, left: 0 });

  const handleEnter = () => {
    if (!enabled || !hostRef.current) return;
    const rect = hostRef.current.getBoundingClientRect();
    if (side === "right") {
      setPos({ top: rect.top + rect.height / 2, left: rect.right + 10 });
    } else if (side === "top") {
      setPos({ top: rect.top - 8, left: rect.left + rect.width / 2 });
    } else {
      setPos({ top: rect.bottom + 8, left: rect.left + rect.width / 2 });
    }
    setVisible(true);
  };

  return (
    <div
      ref={hostRef}
      className={fullWidth ? "inline-flex w-full" : "inline-flex shrink-0"}
      onMouseEnter={handleEnter}
      onMouseLeave={() => setVisible(false)}
    >
      {children}
      {visible &&
        enabled &&
        createPortal(
          <div
            className="crystal-popover fixed z-[9999] px-2.5 py-1.5 text-[12px] font-medium pointer-events-none whitespace-nowrap"
            style={{
              color: "var(--text)",
              borderRadius: "var(--r-pill)",
              top: pos.top,
              left: pos.left,
              transform:
                side === "right"
                  ? "translateY(-50%)"
                  : side === "top"
                  ? "translate(-50%, -100%)"
                  : "translateX(-50%)",
            }}
          >
            {content}
          </div>,
          document.body
        )}
    </div>
  );
};
