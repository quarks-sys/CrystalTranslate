import React from "react";
import {
  BookMarked,
  Clock,
  Cpu,
  MousePointerClick,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";
import { PortalTooltip } from "../ui/PortalTooltip";

export type NavPageId =
  | "workspace"
  | "history"
  | "glossary"
  | "trigger"
  | "engines"
  | "general";

interface NavItem {
  id: NavPageId;
  label: string;
  icon: React.ReactNode;
}

interface NavGroup {
  title: string;
  items: NavItem[];
}

const NAV_GROUPS: NavGroup[] = [
  {
    title: "工作区",
    items: [
      { id: "workspace", label: "实时工作台", icon: <Sparkles size={16} /> },
      { id: "history", label: "翻译历史", icon: <Clock size={16} /> },
      { id: "glossary", label: "收藏与术语库", icon: <BookMarked size={16} /> },
    ],
  },
  {
    title: "系统配置",
    items: [
      { id: "trigger", label: "划词与路由", icon: <MousePointerClick size={16} /> },
      { id: "engines", label: "引擎与模型", icon: <Cpu size={16} /> },
      { id: "general", label: "常规与外观", icon: <SlidersHorizontal size={16} /> },
    ],
  },
];

interface SidebarProps {
  activePage: NavPageId;
  onSelectPage: (page: NavPageId) => void;
  collapsed: boolean;
  holdKeyLabel: string;
  globalEnabled: boolean;
}

/**
 * Crystal UI Spec 4.2 · 214px <-> 64px Collapsible Sidebar
 * All 6 primary items fit cleanly in one viewport (1280x840) with zero clipping.
 */
export const Sidebar: React.FC<SidebarProps> = ({
  activePage,
  onSelectPage,
  collapsed,
  holdKeyLabel,
  globalEnabled,
}) => {
  return (
    <aside
      className="crystal-chrome shrink-0 flex flex-col justify-between transition-all duration-200 select-none z-10"
      style={{
        width: collapsed ? 64 : 214,
        borderRight: "1px solid var(--line)",
      }}
    >
      <nav className="crystal-scroll flex-1 overflow-y-auto py-3 px-2.5 space-y-5">
        {NAV_GROUPS.map((group) => (
          <div key={group.title}>
            {!collapsed && (
              <div
                className="px-2.5 mb-1.5 text-[11px] font-medium tracking-wide"
                style={{ color: "var(--text3)" }}
              >
                {group.title}
              </div>
            )}
            <div className="space-y-1">
              {group.items.map((item) => {
                const active = activePage === item.id;
                return (
                  <PortalTooltip
                    key={item.id}
                    content={item.label}
                    enabled={collapsed}
                    side="right"
                    fullWidth
                  >
                    <button
                      type="button"
                      aria-label={item.label}
                      onClick={() => onSelectPage(item.id)}
                      className={`w-full flex items-center gap-2.5 cursor-pointer transition-all duration-150 ${
                        collapsed ? "justify-center px-0 h-10" : "px-2.5 h-9"
                      }`}
                      style={{
                        borderRadius: "var(--r-btn)",
                        background: active ? "var(--accent-soft)" : "transparent",
                        color: active ? "var(--accent-text)" : "var(--text2)",
                        fontWeight: active ? 600 : 500,
                      }}
                      onMouseEnter={(e) => {
                        if (!active) {
                          e.currentTarget.style.background =
                            "color-mix(in srgb, var(--text) 5%, transparent)";
                          e.currentTarget.style.color = "var(--text)";
                        }
                      }}
                      onMouseLeave={(e) => {
                        if (!active) {
                          e.currentTarget.style.background = "transparent";
                          e.currentTarget.style.color = "var(--text2)";
                        }
                      }}
                    >
                      <span className="shrink-0 inline-flex">{item.icon}</span>
                      {!collapsed && (
                        <span className="text-[13px] truncate">{item.label}</span>
                      )}
                    </button>
                  </PortalTooltip>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      {/* Bottom Compact Gesture Reminder Card */}
      <div className="p-2.5 shrink-0" style={{ borderTop: "1px solid var(--line-subtle)" }}>
        {collapsed ? (
          <PortalTooltip
            content={
              globalEnabled
                ? `按住 ${holdKeyLabel} + 鼠标划词即译`
                : "全局划词监听已暂停"
            }
            side="right"
            fullWidth
          >
            <div
              className="w-full h-9 flex items-center justify-center"
              style={{
                borderRadius: "var(--r-btn)",
                background: globalEnabled
                  ? "var(--accent-soft)"
                  : "color-mix(in srgb, var(--text3) 10%, transparent)",
              }}
            >
              <span
                className="w-2 h-2 rounded-full"
                style={{ background: globalEnabled ? "var(--success)" : "var(--text3)" }}
              />
            </div>
          </PortalTooltip>
        ) : (
          <div
            className="px-3 py-2.5"
            style={{
              borderRadius: "calc(var(--r-card) - 4px)",
              background: "color-mix(in srgb, var(--card-solid) 52%, transparent)",
              border: "1px solid var(--line-subtle)",
            }}
          >
            <div className="flex items-center justify-between">
              <span className="text-[11.5px] font-medium" style={{ color: "var(--text2)" }}>
                划词手势
              </span>
              <span
                className="text-[11px] font-medium"
                style={{ color: globalEnabled ? "var(--success)" : "var(--text3)" }}
              >
                {globalEnabled ? "就绪" : "暂停"}
              </span>
            </div>
            <div className="mt-1.5 flex items-center gap-1.5 text-[11.5px]" style={{ color: "var(--text3)" }}>
              <kbd
                className="px-1.5 py-0.5 text-[11px] font-medium"
                style={{
                  borderRadius: "6px",
                  background: "var(--accent-soft)",
                  color: "var(--accent-text)",
                }}
              >
                {holdKeyLabel}
              </kbd>
              <span>+ 鼠标选取松手</span>
            </div>
          </div>
        )}
      </div>
    </aside>
  );
};
