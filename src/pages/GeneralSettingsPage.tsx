import React from "react";
import {
  Database,
  FolderOpen,
  LayoutTemplate,
  Minimize2,
  Palette,
  Power,
  RotateCcw,
  Trash2,
} from "lucide-react";
import { AppConfig, StatsSummary } from "../lib/types";
import { getThemePreset } from "../lib/themes";
import { DEFAULT_APP_CONFIG } from "../lib/defaults";
import { clearCache, isTauriRuntime, openDataFolder } from "../lib/tauriApi";
import { Button } from "../components/ui/Button";
import { SettingToggleRow } from "../components/ui/Switch";

interface GeneralSettingsPageProps {
  config: AppConfig;
  stats: StatsSummary | null;
  onUpdateConfig: (next: AppConfig) => void;
  onOpenAppearance: () => void;
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
  onRefreshStats: () => void;
}

/**
 * Crystal UI Spec 2.3 · Clean General Settings with Appearance Summary Entry Card
 * Keeps main settings page airy; deep theme/glass/wallpaper controls live inside the Slide-over Studio Drawer.
 */
export const GeneralSettingsPage: React.FC<GeneralSettingsPageProps> = ({
  config,
  stats,
  onUpdateConfig,
  onOpenAppearance,
  onToast,
  onRefreshStats,
}) => {
  const preset = getThemePreset(config.appearance.themeId);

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
    onToast("已清空内存翻译缓存", "success");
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
    <div className="space-y-5 pb-6">
      <div>
        <h1 className="type-page-title">常规与外观</h1>
        <p className="type-caption mt-0.5">管理液态玻璃主题外观、开机自启、悬浮译卡尺寸与数据隐私</p>
      </div>

      {/* Crystal UI Spec 2.3 · Single Summary Entry Card for Appearance Studio Drawer */}
      <section className="crystal-surface p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3.5 min-w-0">
          <div
            className="w-11 h-11 rounded-2xl flex items-center justify-center shrink-0 relative overflow-hidden"
            style={{
              background: "var(--accent-soft)",
              color: "var(--accent-text)",
              border: "1px solid var(--line)",
            }}
          >
            <Palette size={18} />
          </div>
          <div className="min-w-0">
            <div className="flex flex-wrap items-center gap-2">
              <span className="type-section-title">当前视觉风格：{preset.name}</span>
              <span
                className="text-[11px] font-medium px-2 py-0.5"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "var(--accent-soft)",
                  color: "var(--accent-text)",
                }}
              >
                {config.appearance.darkMode ? "深色护眼" : "浅色通透"}
              </span>
              <span
                className="text-[11px] font-medium px-2 py-0.5"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "var(--line-subtle)",
                  color: "var(--text2)",
                }}
              >
                {config.appearance.glassEnabled
                  ? `液态玻璃 ${Math.round(config.appearance.glassOpacity * 100)}%`
                  : "柔雾实底"}
              </span>
              <span className="text-[11px]" style={{ color: "var(--text3)" }}>
                {config.appearance.radiusMode === "refined" ? "精致利落圆角" : "圆润治愈圆角"}
              </span>
            </div>
            <p className="type-caption mt-1">
              内置 7 套男女通用艺术主题、自定义 HEX 一色拆三用、正交液态玻璃与壁纸裁剪调色台
            </p>
          </div>
        </div>

        <Button variant="primary" size="sm" icon={<Palette size={13} />} onClick={onOpenAppearance}>
          打开外观工作室
        </Button>
      </section>

      {/* Startup & System Tray */}
      <section className="crystal-surface p-5 space-y-1">
        <div className="flex items-center gap-2 pb-2">
          <Power size={15} style={{ color: "var(--accent-text)" }} />
          <h2 className="type-section-title">系统集成与托盘行为</h2>
        </div>

        <SettingToggleRow
          icon={<Power size={15} />}
          tone="success"
          title="随 Windows 开机自动启动"
          description="开机后自动在后台监听全局划词手势，随时可用"
          checked={config.general.autostart}
          onChange={(autostart) => patchGeneral({ autostart })}
        />
        <SettingToggleRow
          icon={<Minimize2 size={15} />}
          title="启动时自动隐藏到系统托盘"
          description="静默常驻右下角托盘图标，不打扰桌面焦点"
          checked={config.general.startMinimizedToTray}
          onChange={(startMinimizedToTray) => patchGeneral({ startMinimizedToTray })}
        />
        <SettingToggleRow
          icon={<Minimize2 size={15} />}
          tone="lavender"
          title="点击关闭按钮时隐藏到托盘（而非退出）"
          description="保持划词翻译持续生效，可在托盘右键菜单彻底退出"
          checked={config.general.closeToTray}
          onChange={(closeToTray) => patchGeneral({ closeToTray })}
        />
      </section>

      {/* Floating Popup Preferences */}
      <section className="crystal-surface p-5 space-y-4">
        <div className="flex items-center gap-2">
          <LayoutTemplate size={15} style={{ color: "var(--accent-text)" }} />
          <h2 className="type-section-title">悬浮译卡外观与行为</h2>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
          <div className="space-y-1">
            <div className="flex justify-between text-[12.5px]">
              <span style={{ color: "var(--text2)" }}>译卡默认宽度</span>
              <span className="tabular-nums font-medium" style={{ color: "var(--accent-text)" }}>
                {config.general.popupWidth}px
              </span>
            </div>
            <input
              type="range"
              min={340}
              max={540}
              step={10}
              value={config.general.popupWidth}
              onChange={(e) => patchGeneral({ popupWidth: Number(e.target.value) })}
              className="w-full accent-[var(--accent)] cursor-pointer"
            />
          </div>

          <div className="space-y-1">
            <div className="flex justify-between text-[12.5px]">
              <span style={{ color: "var(--text2)" }}>译文字号</span>
              <span className="tabular-nums font-medium" style={{ color: "var(--accent-text)" }}>
                {config.general.popupFontSize}px
              </span>
            </div>
            <input
              type="range"
              min={13}
              max={18}
              step={1}
              value={config.general.popupFontSize}
              onChange={(e) => patchGeneral({ popupFontSize: Number(e.target.value) })}
              className="w-full accent-[var(--accent)] cursor-pointer"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6">
          <SettingToggleRow
            icon={<LayoutTemplate size={15} />}
            title="点击外部区域自动收起译卡"
            description="译卡处于「钉住」状态时不受此选项影响"
            checked={config.general.popupAutoHideOnBlur}
            onChange={(popupAutoHideOnBlur) => patchGeneral({ popupAutoHideOnBlur })}
          />
          <SettingToggleRow
            icon={<LayoutTemplate size={15} />}
            tone="lavender"
            title="悬浮译卡默认显示原文预览条"
            description="支持点击原文快速修改并按 Enter 重新翻译"
            checked={config.general.popupShowSource}
            onChange={(popupShowSource) => patchGeneral({ popupShowSource })}
          />
        </div>
      </section>

      {/* Data Privacy & Portable Mode */}
      <section className="crystal-surface p-5 space-y-3.5">
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Database size={15} style={{ color: "var(--accent-text)" }} />
            <h2 className="type-section-title">本机数据与绿色便携模式</h2>
          </div>
          <span
            className="text-[11px] font-medium px-2 py-0.5"
            style={{
              borderRadius: "var(--r-pill)",
              background: stats?.portableMode ? "var(--success-soft)" : "var(--line-subtle)",
              color: stats?.portableMode ? "var(--success)" : "var(--text2)",
            }}
          >
            {stats?.portableMode ? "便携模式（数据随程序目录）" : "标准安装模式"}
          </span>
        </div>

        <p className="type-caption font-mono break-all">
          当前数据目录：{stats?.dataDir || "%APPDATA%\\CrystalTranslate"}（在程序同目录新建 portable.flag 即可切换绿色便携版）
        </p>

        <SettingToggleRow
          icon={<Database size={15} />}
          title="本地保存翻译历史记录"
          description="所有记录与密钥仅存本机，关闭后翻译不写入历史库"
          checked={config.general.saveHistory}
          onChange={(saveHistory) => patchGeneral({ saveHistory })}
        />

        <div className="flex flex-wrap items-center gap-2 pt-2">
          <Button size="sm" variant="secondary" icon={<FolderOpen size={13} />} onClick={() => void handleOpenFolder()}>
            打开数据文件夹
          </Button>
          <Button size="sm" variant="secondary" icon={<Trash2 size={13} />} onClick={() => void handleClearCache()}>
            清空瞬时缓存
          </Button>
          <Button
            size="sm"
            variant="danger"
            icon={<RotateCcw size={13} />}
            onClick={() => {
              onUpdateConfig({ ...DEFAULT_APP_CONFIG });
              onToast("已恢复全部默认设置", "accent");
            }}
          >
            恢复出厂默认
          </Button>
        </div>
      </section>
    </div>
  );
};
