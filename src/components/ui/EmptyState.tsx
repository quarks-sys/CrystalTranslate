import React from "react";

interface EmptyStateProps {
  icon: React.ReactNode;
  title: string;
  description: string;
  actions?: React.ReactNode;
}

/**
 * Crystal UI Spec 7.1 · Unified 4-Element EmptyState
 */
export const EmptyState: React.FC<EmptyStateProps> = ({
  icon,
  title,
  description,
  actions,
}) => {
  return (
    <div className="flex flex-col items-center justify-center text-center py-14 px-6">
      <div
        className="w-12 h-12 rounded-2xl flex items-center justify-center mb-3.5"
        style={{
          background: "var(--accent-soft)",
          color: "var(--accent-text)",
          border: "1px solid var(--line)",
        }}
      >
        {icon}
      </div>
      <h3 className="text-[13.5px] font-semibold" style={{ color: "var(--text)" }}>
        {title}
      </h3>
      <p className="text-[12px] mt-1.5 max-w-sm" style={{ color: "var(--text3)" }}>
        {description}
      </p>
      {actions && <div className="mt-4 flex items-center gap-2.5">{actions}</div>}
    </div>
  );
};
