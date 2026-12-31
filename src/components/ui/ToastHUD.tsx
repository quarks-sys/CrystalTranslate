import React from "react";
import { createPortal } from "react-dom";

export interface ToastItem {
  id: string;
  message: string;
  tone?: "accent" | "success" | "warning" | "danger";
}

interface ToastHUDProps {
  toasts: ToastItem[];
}

/**
 * Crystal UI Spec 7.2 · Theme-adaptive Light Glass HUD Capsule
 */
export const ToastHUD: React.FC<ToastHUDProps> = ({ toasts }) => {
  if (toasts.length === 0) return null;

  const dotColor: Record<NonNullable<ToastItem["tone"]>, string> = {
    accent: "var(--accent)",
    success: "var(--success)",
    warning: "var(--warning)",
    danger: "var(--danger)",
  };

  return createPortal(
    <div className="fixed bottom-5 right-5 z-[9999] flex flex-col gap-2 pointer-events-none">
      {toasts.map((toast) => (
        <div
          key={toast.id}
          className="crystal-popover animate-card-in flex items-center gap-2.5 px-3.5 py-2 text-[12.5px] font-medium"
          style={{
            borderRadius: "var(--r-pill)",
            color: "var(--text)",
          }}
        >
          <span
            className="w-2 h-2 rounded-full shrink-0"
            style={{ background: dotColor[toast.tone ?? "accent"] }}
          />
          <span>{toast.message}</span>
        </div>
      ))}
    </div>,
    document.body
  );
};
