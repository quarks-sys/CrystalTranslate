import React, { useCallback, useEffect, useRef, useState } from "react";
import { AppConfig, StatsSummary } from "./lib/types";
import { DEFAULT_APP_CONFIG, formatHoldKeyLabel } from "./lib/defaults";
import { applyAppearanceToDocument } from "./lib/themes";
import {
  getConfig,
  getStats,
  isTauriRuntime,
  onConfigUpdated,
  onMainPrefillText,
  onToggleStateChanged,
  saveConfig,
  setGlobalEnabled,
} from "./lib/tauriApi";
import { AmbientCanvas } from "./components/layout/AmbientCanvas";
import { TitleBar } from "./components/layout/TitleBar";
import { NavPageId, Sidebar } from "./components/layout/Sidebar";
import { AppearanceDrawer } from "./components/layout/AppearanceDrawer";
import { ToastHUD, ToastItem } from "./components/ui/ToastHUD";
import { WorkspacePage } from "./pages/WorkspacePage";
import { HistoryPage } from "./pages/HistoryPage";
import { GlossaryPage } from "./pages/GlossaryPage";
import { TriggerSettingsPage } from "./pages/TriggerSettingsPage";
import { EnginesSettingsPage } from "./pages/EnginesSettingsPage";
import { GeneralSettingsPage } from "./pages/GeneralSettingsPage";

export const App: React.FC = () => {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_APP_CONFIG);
  const [activePage, setActivePage] = useState<NavPageId>("workspace");
  const [appearanceOpen, setAppearanceOpen] = useState(false);
  const [stats, setStats] = useState<StatsSummary | null>(null);
  const [prefillText, setPrefillText] = useState("");
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const saveTimerRef = useRef<number | null>(null);
  const mainScrollRef = useRef<HTMLElement>(null);

  useEffect(() => {
    if (mainScrollRef.current) {
      mainScrollRef.current.scrollTop = 0;
    }
  }, [activePage]);

  const pushToast = useCallback(
    (message: string, tone: ToastItem["tone"] = "accent") => {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`;
      setToasts((prev) => [...prev.slice(-3), { id, message, tone }]);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((t) => t.id !== id));
      }, 2800);
    },
    []
  );

  const refreshStats = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      setStats(await getStats());
    } catch {
      // ignore
    }
  }, []);

  // Apply Crystal UI Spec CSS tokens whenever appearance changes
  useEffect(() => {
    applyAppearanceToDocument(config.appearance);
  }, [config.appearance]);

  // Initial load & Tauri event subscriptions
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void getConfig().then(setConfig).catch(() => {});
    void refreshStats();

    const u1 = onConfigUpdated((next) => setConfig(next));
    const u2 = onToggleStateChanged((enabled) => {
      setConfig((prev) => ({
        ...prev,
        trigger: { ...prev.trigger, enabled },
      }));
      pushToast(
        enabled ? "全局划词翻译已开启" : "全局划词翻译已暂停",
        enabled ? "success" : "warning"
      );
    });
    const u3 = onMainPrefillText((text) => {
      setPrefillText(text);
      setActivePage("workspace");
    });

    return () => {
      u1.then((u) => u()).catch(() => {});
      u2.then((u) => u()).catch(() => {});
      u3.then((u) => u()).catch(() => {});
    };
  }, [pushToast, refreshStats]);

  // Persist config updates smoothly with light debounce
  const updateConfig = useCallback((next: AppConfig) => {
    setConfig(next);
    if (!isTauriRuntime()) return;
    if (saveTimerRef.current) {
      window.clearTimeout(saveTimerRef.current);
    }
    saveTimerRef.current = window.setTimeout(() => {
      void saveConfig(next).catch(() => {});
    }, 180);
  }, []);

  // Ctrl+B sidebar collapse shortcut (Crystal UI Spec 4.2)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setConfig((prev) => {
          const next: AppConfig = {
            ...prev,
            appearance: {
              ...prev.appearance,
              sidebarCollapsed: !prev.appearance.sidebarCollapsed,
            },
          };
          if (isTauriRuntime()) void saveConfig(next).catch(() => {});
          return next;
        });
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const handleToggleGlobalEnabled = async (enabled: boolean) => {
    setConfig((prev) => ({
      ...prev,
      trigger: { ...prev.trigger, enabled },
    }));
    if (isTauriRuntime()) {
      try {
        await setGlobalEnabled(enabled);
      } catch (e) {
        pushToast(String(e), "danger");
      }
    } else {
      pushToast(
        enabled ? "全局划词翻译已开启" : "全局划词翻译已暂停",
        enabled ? "success" : "warning"
      );
    }
  };

  return (
    <div className="relative w-full h-full flex flex-col overflow-hidden">
      <AmbientCanvas appearance={config.appearance} />

      <TitleBar
        sidebarCollapsed={config.appearance.sidebarCollapsed}
        onToggleSidebar={() =>
          updateConfig({
            ...config,
            appearance: {
              ...config.appearance,
              sidebarCollapsed: !config.appearance.sidebarCollapsed,
            },
          })
        }
        darkMode={config.appearance.darkMode}
        onToggleDarkMode={() =>
          updateConfig({
            ...config,
            appearance: {
              ...config.appearance,
              darkMode: !config.appearance.darkMode,
            },
          })
        }
        onOpenAppearance={() => setAppearanceOpen(true)}
        globalEnabled={config.trigger.enabled}
        onToggleGlobalEnabled={() => void handleToggleGlobalEnabled(!config.trigger.enabled)}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        <Sidebar
          activePage={activePage}
          onSelectPage={setActivePage}
          collapsed={config.appearance.sidebarCollapsed}
          holdKeyLabel={formatHoldKeyLabel(config.trigger.holdKey)}
          globalEnabled={config.trigger.enabled}
        />

        <main
          ref={mainScrollRef}
          className="crystal-scroll flex-1 overflow-y-auto overflow-x-hidden px-6 pt-5"
        >
          <div className="max-w-[1040px] mx-auto animate-card-in" key={activePage}>
            {activePage === "workspace" && (
              <WorkspacePage
                config={config}
                stats={stats}
                prefillText={prefillText}
                onConsumePrefill={() => setPrefillText("")}
                onToggleGlobalEnabled={(en) => void handleToggleGlobalEnabled(en)}
                onToast={pushToast}
                onRefreshStats={() => void refreshStats()}
              />
            )}

            {activePage === "history" && (
              <HistoryPage
                onToast={pushToast}
                onJumpToWorkspace={(txt) => {
                  setPrefillText(txt);
                  setActivePage("workspace");
                }}
                onStatsChanged={() => void refreshStats()}
              />
            )}

            {activePage === "glossary" && (
              <GlossaryPage
                onToast={pushToast}
                onStatsChanged={() => void refreshStats()}
              />
            )}

            {activePage === "trigger" && (
              <TriggerSettingsPage config={config} onUpdateConfig={updateConfig} />
            )}

            {activePage === "engines" && (
              <EnginesSettingsPage
                config={config}
                onUpdateConfig={updateConfig}
                onToast={pushToast}
              />
            )}

            {activePage === "general" && (
              <GeneralSettingsPage
                config={config}
                stats={stats}
                onUpdateConfig={updateConfig}
                onOpenAppearance={() => setAppearanceOpen(true)}
                onToast={pushToast}
                onRefreshStats={() => void refreshStats()}
              />
            )}
          </div>
        </main>
      </div>

      <AppearanceDrawer
        open={appearanceOpen}
        appearance={config.appearance}
        onChange={(appearance) => updateConfig({ ...config, appearance })}
        onClose={() => setAppearanceOpen(false)}
      />

      <ToastHUD toasts={toasts} />
    </div>
  );
};

export default App;
