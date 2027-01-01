import React from "react";
import {
  ArrowLeft,
  BookMarked,
  Clock,
  Cpu,
  MousePointerClick,
  SlidersHorizontal,
  Sparkles,
  Stethoscope,
} from "lucide-react";
import { PortalTooltip } from "../ui/PortalTooltip";

export type NavPageId =
  | "workspace"
  | "history"
  | "glossary"
  | "trigger"
  | "engines"
  | "general"
  | "diagnosis";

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
    title: "工具",
    items: [
      { id: "workspace", label: "试译", icon: <Sparkles size={16} /> },
      { id: "history", label: "翻译历史", icon: <Clock size={16} /> },
      { id: "glossary", label: "术语库", icon: <BookMarked size={16} /> },
      { id: "diagnosis", label: "按了没反应？", icon: <Stethoscope size={16} /> },
    ],
  },
  {
    title: "设置",
    items: [
      { id: "trigger", label: "划词与语言", icon: <MousePointerClick size={16} /> },
      { id: "engines", label: "引擎与模型", icon: <Cpu size={16} /> },
      { id: "general", label: "常规与外观", icon: <SlidersHorizontal size={16} /> },
    ],
  },
];

interface SidebarProps {
  activePage: NavPageId;
  onSelectPage: (page: NavPageId) => void;
  onBack: () => void;
  collapsed: boolean;
  holdKeyLabel: string;
  globalEnabled: boolean;
}

/**
 * Collapsible sidebar, 214px <-> 64px.
 * All 7 items fit cleanly in one viewport (1280x840) with zero clipping.
 */
export const Sidebar: React.FC<SidebarProps> = ({
  activePage,
  onSelectPage,
  onBack,
  collapsed,
  holdKeyLabel,
  globalEnabled,
}) => {
  return (
    <aside
      className="crystal-chrome crystal-sidebar shrink-0 flex flex-col justify-between transition-all duration-200 select-none z-10"
      style={{
        width: collapsed ? 64 : 214,
        borderRight: "1px solid var(--line)",
      }}
    >
      <nav className="crystal-scroll flex-1 overflow-y-auto py-3 px-2.5 space-y-5">
        <PortalTooltip content="返回首页" enabled={collapsed} side="right" fullWidth>
          <button
            type="button"
            aria-label="返回首页"
            onClick={onBack}
            className={`w-full h-9 flex items-center gap-2.5 cursor-pointer transition-colors text-[var(--text2)] hover:text-[var(--text)] hover:bg-[color-mix(in_srgb,var(--text)_5%,transparent)] ${
              collapsed ? "justify-center" : "px-2.5"
            }`}
            style={{ borderRadius: "var(--r-btn)" }}
          >
            <ArrowLeft size={16} className="shrink-0" />
            {!collapsed && <span className="text-[14px] font-medium">返回首页</span>}
          </button>
        </PortalTooltip>
        {NAV_GROUPS.map((group) => (
          <div key={group.title}>
            {!collapsed && (
              <div
                className="px-2.5 mb-1.5 text-[12px] font-medium"
                style={{ color: "var(--text3)" }}
              >
                {group.title}
              </div>
            )}
            <div className="space-y-0.5">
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
                      aria-current={active ? "page" : undefined}
                      onClick={() => onSelectPage(item.id)}
                      className={`w-full flex items-center gap-2.5 cursor-pointer transition-all duration-150 ${
                        collapsed ? "justify-center px-0 h-10" : "px-2.5 h-9"
                      }`}
                      style={{
                        borderRadius: "var(--r-btn)",
                        background: active
                          ? "color-mix(in srgb, var(--text) 7%, transparent)"
                          : "transparent",
                        color: active ? "var(--text)" : "var(--text2)",
                        fontWeight: 500,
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
                        <span className="text-[14px] truncate">{item.label}</span>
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
                ? `选中文字，按 ${holdKeyLabel} 翻译`
                : "已暂停"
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
          <div className="px-2.5 py-1 flex items-center gap-2 type-caption">
            {globalEnabled ? (
              <>
                <span>选中文字，按</span>
                <kbd className="crystal-tag">{holdKeyLabel}</kbd>
              </>
            ) : (
              <span>划词翻译已暂停</span>
            )}
          </div>
        )}
      </div>
    </aside>
  );
};
