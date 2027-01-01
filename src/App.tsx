import React, { useCallback, useEffect, useRef, useState } from "react";
import { AppConfig, StatsSummary } from "./lib/types";
import { DEFAULT_APP_CONFIG, formatHoldKeyLabel } from "./lib/defaults";
import { useAppearance } from "./lib/appearance";
import {
  getConfig,
  getShortcutProblems,
  getStats,
  isTauriRuntime,
  onConfigUpdated,
  onMainPrefillText,
  onShortcutProblems,
  onToggleStateChanged,
  pageReady,
  saveConfig,
  setGlobalEnabled,
} from "./lib/tauriApi";
import { TitleBar } from "./components/layout/TitleBar";
import { NavPageId, Sidebar } from "./components/layout/Sidebar";
import { ToastHUD, ToastItem } from "./components/ui/ToastHUD";
import { HomePage } from "./pages/HomePage";
import { WorkspacePage } from "./pages/WorkspacePage";
import { HistoryPage } from "./pages/HistoryPage";
import { GlossaryPage } from "./pages/GlossaryPage";
import { TriggerSettingsPage } from "./pages/TriggerSettingsPage";
import { EnginesSettingsPage } from "./pages/EnginesSettingsPage";
import { GeneralSettingsPage } from "./pages/GeneralSettingsPage";
import { DiagnosisPage } from "./pages/DiagnosisPage";
import { version } from "../package.json";

export const App: React.FC = () => {
  const [config, setConfig] = useState<AppConfig>(DEFAULT_APP_CONFIG);
  const [activePage, setActivePage] = useState<"home" | NavPageId>("home");
  const [loaded, setLoaded] = useState(!isTauriRuntime());
  const [stats, setStats] = useState<StatsSummary | null>(null);
  const [prefillText, setPrefillText] = useState("");
  const [takenShortcuts, setTakenShortcuts] = useState<string[]>([]);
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

  const dark = useAppearance(config.appearance);

  // Initial load & Tauri event subscriptions
  useEffect(() => {
    if (!isTauriRuntime()) return;
    void getConfig()
      .then((next) => {
        setConfig(next);
        setLoaded(true);
        void refreshStats();
      })
      .catch((e) => pushToast(`读取设置失败，请重新打开软件：${String(e)}`, "danger"));

    const u1 = onConfigUpdated((next) => setConfig(next));
    const u2 = onToggleStateChanged((enabled) => {
      setConfig((prev) => ({
        ...prev,
        trigger: { ...prev.trigger, enabled },
      }));
      pushToast(
        enabled ? "划词翻译已开启" : "划词翻译已暂停",
        enabled ? "success" : "warning"
      );
    });
    void getShortcutProblems().then(setTakenShortcuts).catch(() => {});
    const u4 = onShortcutProblems(setTakenShortcuts);
    const openWithText = (text: string) => {
      setPrefillText(text);
      setActivePage("workspace");
    };
    const u3 = onMainPrefillText(openWithText);
    void u3
      .then(() => pageReady<string>())
      .then((text) => text && openWithText(text))
      .catch(() => {});

    return () => {
      u1.then((u) => u()).catch(() => {});
      u2.then((u) => u()).catch(() => {});
      u3.then((u) => u()).catch(() => {});
      u4.then((u) => u()).catch(() => {});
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

  // The window frame is drawn by Windows, so it needs to know what "follow the system" means now.
  // Waiting for the saved config matters: saving earlier would overwrite it with the defaults.
  useEffect(() => {
    if (loaded && config.appearance.darkMode !== dark) {
      updateConfig({ ...config, appearance: { ...config.appearance, darkMode: dark } });
    }
  }, [loaded, dark, config, updateConfig]);

  // Ctrl+B sidebar collapse shortcut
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
        enabled ? "划词翻译已开启" : "划词翻译已暂停",
        enabled ? "success" : "warning"
      );
    }
  };

  const atHome = activePage === "home";

  return (
    <div className="relative w-full h-full flex flex-col overflow-hidden">
      <TitleBar
        advanced={!atHome}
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
        globalEnabled={config.trigger.enabled}
        onToggleGlobalEnabled={() => void handleToggleGlobalEnabled(!config.trigger.enabled)}
      />

      <div className="flex-1 flex min-h-0 overflow-hidden">
        {!atHome && (
          <Sidebar
            activePage={activePage}
            onSelectPage={setActivePage}
            onBack={() => setActivePage("home")}
            collapsed={config.appearance.sidebarCollapsed}
            holdKeyLabel={formatHoldKeyLabel(config.trigger.holdKey)}
            globalEnabled={config.trigger.enabled}
          />
        )}

        <main
          ref={mainScrollRef}
          className="crystal-scroll flex-1 overflow-y-auto overflow-x-hidden px-6 pt-5"
        >
          <div
            className={`${atHome ? "max-w-[680px]" : "max-w-[1040px]"} mx-auto animate-card-in`}
            key={activePage}
          >
            {atHome && loaded && (
              <HomePage
                config={config}
                onUpdateConfig={updateConfig}
                onToggleEnabled={(en) => void handleToggleGlobalEnabled(en)}
                onOpenAdvanced={() => setActivePage("trigger")}
                onOpenHistory={() => setActivePage("history")}
                onOpenDiagnosis={() => setActivePage("diagnosis")}
                onToast={pushToast}
              />
            )}

            {activePage === "workspace" && (
              <WorkspacePage
                appearance={config.appearance}
                stats={stats}
                prefillText={prefillText}
                onConsumePrefill={() => setPrefillText("")}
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
              <TriggerSettingsPage
                config={config}
                takenShortcuts={takenShortcuts}
                onUpdateConfig={updateConfig}
              />
            )}

            {activePage === "engines" && (
              <EnginesSettingsPage
                config={config}
                onUpdateConfig={updateConfig}
                onToast={pushToast}
              />
            )}

            {activePage === "diagnosis" && <DiagnosisPage version={version} onToast={pushToast} />}

            {activePage === "general" && (
              <GeneralSettingsPage
                config={config}
                version={version}
                stats={stats}
                onUpdateConfig={updateConfig}
                onToast={pushToast}
                onRefreshStats={() => void refreshStats()}
              />
            )}
          </div>
        </main>
      </div>

      <ToastHUD toasts={toasts} />
    </div>
  );
};

export default App;
