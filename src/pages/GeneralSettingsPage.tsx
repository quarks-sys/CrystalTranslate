import React, { useState } from "react";
import { FolderOpen } from "lucide-react";
import { AppConfig, AppearanceMode, StatsSummary, UpdateInfo } from "../lib/types";
import { DEFAULT_APP_CONFIG } from "../lib/defaults";
import { backupSettings, checkUpdate, clearCache, isTauriRuntime, openDataFolder, openDownloadPage } from "../lib/tauriApi";
import { Button } from "../components/ui/Button";
import { ConfirmButton } from "../components/ui/ConfirmButton";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { SettingRangeRow, SettingRow, SettingToggleRow } from "../components/ui/SettingRow";
import { WaitingLightSettings } from "../components/ui/WaitingLightSettings";

interface GeneralSettingsPageProps {
  config: AppConfig;
  version: string;
  stats: StatsSummary | null;
  onUpdateConfig: (next: AppConfig) => void;
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
  onRefreshStats: () => void;
}

export const GeneralSettingsPage: React.FC<GeneralSettingsPageProps> = ({
  config,
  version,
  stats,
  onUpdateConfig,
  onToast,
  onRefreshStats,
}) => {
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [checking, setChecking] = useState(false);

  const patchGeneral = (partial: Partial<AppConfig["general"]>) => {
    onUpdateConfig({
      ...config,
      general: { ...config.general, ...partial },
    });
  };

  const handleClearCache = async () => {
    if (isTauriRuntime()) {
      await clearCache();
      onRefreshStats();
    }
    onToast("已清空翻译缓存", "success");
  };

  const handleReset = async () => {
    try {
      if (isTauriRuntime()) await backupSettings();
    } catch (e) {
      onToast(String(e), "danger");
      return;
    }
    const { onboarded, trayHintShown } = config.general;
    onUpdateConfig({
      ...DEFAULT_APP_CONFIG,
      general: { ...DEFAULT_APP_CONFIG.general, onboarded, trayHintShown },
    });
    onToast("已恢复默认，旧设置备份在数据文件夹的 config.backup.json", "accent");
  };

  const handleCheckUpdate = async () => {
    if (!isTauriRuntime()) return;
    setChecking(true);
    try {
      setUpdate(await checkUpdate());
    } catch (e) {
      onToast(String(e), "danger");
    } finally {
      setChecking(false);
    }
  };

  const handleOpenFolder = async () => {
    if (!isTauriRuntime()) {
      onToast("预览模式下无本地数据目录", "accent");
      return;
    }
    try {
      await openDataFolder();
    } catch (e) {
      onToast(String(e), "danger");
    }
  };

  return (
    <div className="space-y-4 pb-6">
      <div className="pb-2">
        <h1 className="type-page-title">常规与外观</h1>
        <p className="type-body mt-1">外观、托盘、悬浮卡和本机数据</p>
      </div>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">外观</h2>
        <SettingRow title="界面颜色">
          <SegmentedControl<AppearanceMode>
            value={config.appearance.mode || (config.appearance.darkMode ? "dark" : "light")}
            onChange={(mode) =>
              onUpdateConfig({ ...config, appearance: { ...config.appearance, mode } })
            }
            options={[
              { value: "light", label: "浅色" },
              { value: "dark", label: "深色" },
              { value: "system", label: "跟随系统" },
            ]}
          />
        </SettingRow>
        <WaitingLightSettings
          appearance={config.appearance}
          onChange={(partial) =>
            onUpdateConfig({ ...config, appearance: { ...config.appearance, ...partial } })
          }
        />
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">启动与托盘</h2>
        <SettingToggleRow
          title="启动时不显示窗口"
          description="只在右下角托盘里运行"
          checked={config.general.startMinimizedToTray}
          onChange={(startMinimizedToTray) => patchGeneral({ startMinimizedToTray })}
        />
        <SettingToggleRow
          title="关闭窗口后继续在托盘运行"
          description="划词翻译保持可用；要完全退出，请右键托盘图标"
          checked={config.general.closeToTray}
          onChange={(closeToTray) => patchGeneral({ closeToTray })}
        />
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">悬浮卡</h2>
        <SettingRangeRow
          title="宽度"
          min={340}
          max={540}
          step={10}
          value={config.general.popupWidth}
          onChange={(popupWidth) => patchGeneral({ popupWidth })}
        />
        <SettingRangeRow
          title="译文字号"
          min={13}
          max={18}
          step={1}
          value={config.general.popupFontSize}
          onChange={(popupFontSize) => patchGeneral({ popupFontSize })}
        />
        <SettingToggleRow
          title="点击外面自动收起"
          description="钉住悬浮卡时不会收起"
          checked={config.general.popupAutoHideOnBlur}
          onChange={(popupAutoHideOnBlur) => patchGeneral({ popupAutoHideOnBlur })}
        />
        <SettingToggleRow
          title="显示原文"
          checked={config.general.popupShowSource}
          onChange={(popupShowSource) => patchGeneral({ popupShowSource })}
        />
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">本机数据</h2>
        <SettingToggleRow
          title="保存翻译历史"
          description="历史和密钥只存在这台电脑上"
          checked={config.general.saveHistory}
          onChange={(saveHistory) => patchGeneral({ saveHistory })}
        />
        <SettingRow
          title={stats?.portableMode ? "数据位置（便携模式）" : "数据位置"}
          description={
            <>
              <div className="selectable-text break-all">
                {stats?.dataDir || "%APPDATA%\\com.crystaltranslate.desktop"}
              </div>
              {!stats?.portableMode && (
                <div>想让数据跟着程序走，在程序所在的文件夹里新建一个 portable.flag 文件</div>
              )}
            </>
          }
        >
          <Button size="sm" icon={<FolderOpen size={14} />} onClick={() => void handleOpenFolder()}>
            打开文件夹
          </Button>
        </SettingRow>
        <SettingRow title="翻译缓存" description={`${stats?.cacheEntries ?? 0} 条，清空后同一句话会重新联网翻译`}>
          <Button size="sm" onClick={() => void handleClearCache()}>
            清空缓存
          </Button>
        </SettingRow>
        <SettingRow title="恢复默认设置" description="所有设置和填写的密钥都会清掉，历史和术语保留">
          <ConfirmButton
            size="sm"
            confirmLabel="再点一次，确认恢复"
            onConfirm={() => void handleReset()}
          >
            恢复默认
          </ConfirmButton>
        </SettingRow>
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">版本</h2>
        <SettingRow
          title={`晶译 ${version}`}
          description={
            !update
              ? "只在你点击时联网检查，不会自动下载"
              : update.newer
                ? `有新版本 ${update.newer}${update.prerelease ? "（测试版）" : ""}`
                : "已经是最新版本"
          }
        >
          {update?.newer ? (
            <Button size="sm" variant="primary" onClick={() => void openDownloadPage()}>
              打开下载页
            </Button>
          ) : (
            <Button size="sm" disabled={checking} onClick={() => void handleCheckUpdate()}>
              {checking ? "检查中…" : "检查新版本"}
            </Button>
          )}
        </SettingRow>
      </section>
    </div>
  );
};
