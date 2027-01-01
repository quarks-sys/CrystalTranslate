import React, { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  Copy,
  Minus,
  PanelLeftClose,
  PanelLeftOpen,
  Square,
  X,
} from "lucide-react";
import { version } from "../../../package.json";
import { isTauriRuntime } from "../../lib/tauriApi";
import { PortalTooltip } from "../ui/PortalTooltip";

interface TitleBarProps {
  /** The home page has no sidebar and shows the main switch itself. */
  advanced: boolean;
  sidebarCollapsed: boolean;
  onToggleSidebar: () => void;
  globalEnabled: boolean;
  onToggleGlobalEnabled: () => void;
}

/**
 * Title bar for the frameless window, 40px high.
 */
export const TitleBar: React.FC<TitleBarProps> = ({
  advanced,
  sidebarCollapsed,
  onToggleSidebar,
  globalEnabled,
  onToggleGlobalEnabled,
}) => {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    win.isMaximized().then(setMaximized).catch(() => {});
    const unlistenPromise = win.onResized(() => {
      win.isMaximized().then(setMaximized).catch(() => {});
    });
    return () => {
      unlistenPromise.then((u) => u()).catch(() => {});
    };
  }, []);

  const handleDragDoubleClick = async () => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    await win.toggleMaximize();
    setMaximized(await win.isMaximized());
  };

  const handleMinimize = () => {
    if (isTauriRuntime()) getCurrentWindow().minimize();
  };

  const handleToggleMax = async () => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    await win.toggleMaximize();
    setMaximized(await win.isMaximized());
  };

  const handleClose = () => {
    if (isTauriRuntime()) getCurrentWindow().close();
  };

  return (
    <header
      className="crystal-chrome h-[40px] shrink-0 flex items-center justify-between px-2.5 select-none z-20 overflow-hidden"
      style={{ borderBottom: "1px solid var(--line)" }}
    >
      {/* Left: Sidebar Toggle + Divider + Brand & Live Status */}
      <div className="flex items-center gap-2 shrink-0 whitespace-nowrap">
        {advanced && (
          <>
            <PortalTooltip content={sidebarCollapsed ? "展开侧栏 (Ctrl+B)" : "收起侧栏 (Ctrl+B)"} side="bottom">
              <button
                type="button"
                onClick={onToggleSidebar}
                className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--accent-soft)] shrink-0"
                style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                aria-label="切换侧栏"
              >
                {sidebarCollapsed ? <PanelLeftOpen size={15} /> : <PanelLeftClose size={15} />}
              </button>
            </PortalTooltip>
            <span className="w-[1px] h-4 shrink-0" style={{ background: "var(--line)" }} />
          </>
        )}

        <div className="flex items-center gap-2 pl-0.5 shrink-0">
          <img
            src="/assets/app-icon.png"
            alt="CrystalTranslate"
            className="w-5 h-5 rounded-[6px] object-cover shrink-0"
          />
          <span className="text-[13px] font-semibold tracking-tight whitespace-nowrap" style={{ color: "var(--text)" }}>
            CrystalTranslate
          </span>
          <span className="type-caption">v{version}</span>
        </div>

        {advanced && (
          <button
            type="button"
            onClick={onToggleGlobalEnabled}
            aria-pressed={globalEnabled}
            title={globalEnabled ? "点击暂停" : "点击开启"}
            className="ml-1 inline-flex items-center gap-1.5 px-2.5 py-1 text-[12px] font-medium cursor-pointer transition-all hover:opacity-90 active:scale-[0.97] shrink-0 whitespace-nowrap"
            style={{
              borderRadius: "var(--r-pill)",
              background: globalEnabled ? "var(--success-soft)" : "color-mix(in srgb, var(--text3) 14%, transparent)",
              color: globalEnabled ? "var(--success)" : "var(--text2)",
              border: "1px solid var(--line-subtle)",
            }}
          >
            <span
              className="w-1.5 h-1.5 rounded-full shrink-0"
              style={{ background: globalEnabled ? "var(--success)" : "var(--text3)" }}
            />
            <span>{globalEnabled ? "划词翻译已开启" : "划词翻译已暂停"}</span>
          </button>
        )}
      </div>

      {/* Center: Pure Drag Region */}
      <div
        data-tauri-drag-region
        onDoubleClick={handleDragDoubleClick}
        className="flex-1 h-full mx-3 cursor-default"
      />

      {/* Right: Global Low-Freq Tools + Divider + Window Controls */}
      <div className="flex items-center gap-1 shrink-0">
        <button
          type="button"
          onClick={handleMinimize}
          className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[color-mix(in_srgb,var(--text)_8%,transparent)]"
          style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
          aria-label="最小化"
        >
          <Minus size={14} />
        </button>

        <button
          type="button"
          onClick={handleToggleMax}
          className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[color-mix(in_srgb,var(--text)_8%,transparent)]"
          style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
          aria-label="最大化"
        >
          {maximized ? <Copy size={12} /> : <Square size={12} />}
        </button>

        <button
          type="button"
          onClick={handleClose}
          className="w-7 h-7 flex items-center justify-center cursor-pointer transition-colors hover:bg-[var(--danger-soft)] hover:text-[var(--danger)]"
          style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
          aria-label="隐藏到托盘"
        >
          <X size={14} />
        </button>
      </div>
    </header>
  );
};
