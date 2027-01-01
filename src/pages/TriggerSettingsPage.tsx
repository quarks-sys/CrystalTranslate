import React, { useState } from "react";
import {
  ArrowLeftRight,
  ClipboardCheck,
  Keyboard,
  MousePointerClick,
  Plus,
  Power,
  Replace,
  ShieldBan,
  Undo2,
  X,
} from "lucide-react";
import {
  AppConfig,
  HoldTriggerKey,
  SimplifiedTargetMode,
  TargetLang,
  TraditionalVariant,
} from "../lib/types";
import { formatHoldKeyLabel, HOLD_KEY_OPTIONS } from "../lib/defaults";
import { SettingToggleRow } from "../components/ui/Switch";
import { PortalSelect } from "../components/ui/PortalSelect";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { Button } from "../components/ui/Button";
import { HotkeyInput } from "../components/ui/HotkeyInput";

const COMMON_SHORTCUTS = ["C", "V", "X", "A", "S", "Y", "F", "P", "N", "W", "T"].map((k) => `Ctrl+${k}`);
const TAP_KEYS: HoldTriggerKey[] = ["alt", "right_alt", "ctrl", "right_ctrl"];

interface TriggerSettingsPageProps {
  config: AppConfig;
  onUpdateConfig: (next: AppConfig) => void;
}

export const TriggerSettingsPage: React.FC<TriggerSettingsPageProps> = ({
  config,
  onUpdateConfig,
}) => {
  const [newBlacklistProc, setNewBlacklistProc] = useState("");

  const patchTrigger = (partial: Partial<AppConfig["trigger"]>) => {
    onUpdateConfig({
      ...config,
      trigger: { ...config.trigger, ...partial },
    });
  };

  const patchRouting = (partial: Partial<AppConfig["routing"]>) => {
    onUpdateConfig({
      ...config,
      routing: { ...config.routing, ...partial },
    });
  };

  const checkHotkey = (field: "undoHotkey" | "selectThenHotkey" | "globalToggleHotkey") =>
    (next: string): string | null => {
      if (COMMON_SHORTCUTS.includes(next)) return `${next} 是常用快捷键，请换一个`;
      if (next === "Ctrl+Z" && field !== "undoHotkey") return "Ctrl+Z 要留给撤回，请换一个";
      const taken = (["undoHotkey", "selectThenHotkey", "globalToggleHotkey"] as const).some(
        (f) => f !== field && config.trigger[f] === next
      );
      return taken ? `${next} 已被本页另一个快捷键使用` : null;
    };
  const holdKeyLabel = formatHoldKeyLabel(config.trigger.holdKey);
  const canTap = TAP_KEYS.includes(config.trigger.holdKey);

  const addBlacklist = () => {
    const clean = newBlacklistProc.trim();
    if (!clean) return;
    if (!config.trigger.blacklistProcesses.includes(clean)) {
      patchTrigger({
        blacklistProcesses: [...config.trigger.blacklistProcesses, clean],
      });
    }
    setNewBlacklistProc("");
  };

  const removeBlacklist = (name: string) => {
    patchTrigger({
      blacklistProcesses: config.trigger.blacklistProcesses.filter((x) => x !== name),
    });
  };

  return (
    <div className="space-y-5 pb-6">
      <div>
        <h1 className="type-page-title">划词手势与语言路由</h1>
        <p className="type-caption mt-0.5">
          自定义全局启停开关、按住快捷键选词方式、双向语言目标以及应用黑名单
        </p>
      </div>

      {/* Section 1: Global Switch & Hold-Key Gesture */}
      <section className="crystal-surface p-5 space-y-4">
        <div className="flex items-center gap-2">
          <MousePointerClick size={15} style={{ color: "var(--accent-text)" }} />
          <h2 className="type-section-title">核心触发方式（按住快捷键 + 鼠标选取）</h2>
        </div>

        <SettingToggleRow
          icon={<Power size={15} />}
          tone="success"
          title="启用全局划词翻译监听"
          description="开启后在任意 Windows 软件中生效，可通过系统托盘或全局热键随时一键暂停"
          checked={config.trigger.enabled}
          onChange={(enabled) => patchTrigger({ enabled })}
          badge={config.trigger.enabled ? "运行中" : "已暂停"}
        />

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-1">
          <div className="space-y-1.5">
            <label className="type-label block">主触发按住键（配合鼠标选词）</label>
            <PortalSelect<HoldTriggerKey>
              value={config.trigger.holdKey}
              onChange={(holdKey) => patchTrigger({ holdKey })}
              options={HOLD_KEY_OPTIONS}
            />
            <p className="type-caption">
              推荐 Alt：可流畅划选浏览器超链接内文字，且自动屏蔽菜单栏误触
            </p>
          </div>

          <div className="space-y-1.5">
            <label className="type-label block">副触发按住键（可选 · 直达第二目标）</label>
            <div className="flex items-center gap-2">
              <PortalSelect<HoldTriggerKey | "none">
                className="flex-1"
                value={config.trigger.secondaryHoldKey}
                onChange={(secondaryHoldKey) => patchTrigger({ secondaryHoldKey })}
                options={[
                  { value: "none", label: "不启用副触发键" },
                  ...HOLD_KEY_OPTIONS,
                ]}
              />
              {config.trigger.secondaryHoldKey !== "none" && (
                <PortalSelect<TargetLang>
                  className="w-[140px]"
                  value={config.trigger.secondaryTarget}
                  onChange={(secondaryTarget) => patchTrigger({ secondaryTarget })}
                  options={[
                    { value: "zh-TW", label: "强制繁体" },
                    { value: "en", label: "强制英文" },
                    { value: "zh-Hans", label: "强制简体" },
                    { value: "both", label: "英+繁双栏" },
                  ]}
                />
              )}
            </div>
            <p className="type-caption">
              例如主热键按住 Alt 智能中⇄英，副热键按住右 Alt 直接转繁体中文
            </p>
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6">
          <SettingToggleRow
            icon={<MousePointerClick size={15} />}
            title="按住键 + 鼠标拖拽选词松手自动译"
            description={`拖拽位移大于 ${config.trigger.dragMinDistancePx}px 时触发，防止单点误触`}
            checked={config.trigger.enableDragSelect}
            onChange={(enableDragSelect) => patchTrigger({ enableDragSelect })}
          />
          <SettingToggleRow
            icon={<MousePointerClick size={15} />}
            tone="lavender"
            title="按住键 + 鼠标双击单词自动译"
            description="查英文单词或短语时，按住触发键双击即可瞬时弹出音标与释义"
            checked={config.trigger.enableDoubleClickSelect}
            onChange={(enableDoubleClickSelect) => patchTrigger({ enableDoubleClickSelect })}
          />
          <SettingToggleRow
            icon={<Keyboard size={15} />}
            title="Alt 松开时屏蔽应用顶部菜单栏聚焦"
            description="向系统注入安全哑扫描码，消除 Windows 按下 Alt 误激活菜单栏的问题"
            checked={config.trigger.suppressAltMenu}
            onChange={(suppressAltMenu) => patchTrigger({ suppressAltMenu })}
          />
          {canTap && (
            <SettingToggleRow
              icon={<Keyboard size={15} />}
              title={`先选中文字，再单按一下 ${holdKeyLabel} 翻译`}
              description="刚选过文字才生效，组合键（如 Alt+Tab）和长按不会触发"
              checked={config.trigger.tapHoldKeyTranslate}
              onChange={(tapHoldKeyTranslate) => patchTrigger({ tapHoldKeyTranslate })}
            />
          )}
          <SettingToggleRow
            icon={<Keyboard size={15} />}
            tone="lavender"
            title="同时兼容「先选词、再按热键」模式"
            description="不按住快捷键时，先用鼠标常规选中文字再按组合热键也能触发"
            checked={config.trigger.enableSelectThenHotkey}
            onChange={(enableSelectThenHotkey) => patchTrigger({ enableSelectThenHotkey })}
          />
          <SettingToggleRow
            icon={<Replace size={15} />}
            tone="success"
            title="划词翻译后自动替换原句"
            description="在输入框/编辑器选词后直接原地替换为译文；悬浮窗内也可随时一键切换"
            checked={config.trigger.autoReplaceSelection}
            onChange={(autoReplaceSelection) => patchTrigger({ autoReplaceSelection })}
          />
          <SettingToggleRow
            icon={<Undo2 size={15} />}
            tone="lavender"
            title="替换原句后支持鼠标右键一键撤回"
            description={`替换后 ${config.trigger.rightClickUndoWindowSecs} 秒内（或右击悬浮窗）点鼠标右键即秒还原原句，开始正常打字自动失效`}
            checked={config.trigger.rightClickUndoReplace}
            onChange={(rightClickUndoReplace) => patchTrigger({ rightClickUndoReplace })}
          />
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4 pt-1">
          <div className="space-y-1.5">
            <label className="type-label block">撤回替换快捷键</label>
            <HotkeyInput
              ariaLabel="撤回替换快捷键"
              value={config.trigger.undoHotkey}
              onChange={(undoHotkey) => patchTrigger({ undoHotkey })}
              validate={checkHotkey("undoHotkey")}
            />
          </div>
          <div className="space-y-1.5">
            <label className="type-label block">全局启停切换热键</label>
            <HotkeyInput
              ariaLabel="全局启停切换热键"
              value={config.trigger.globalToggleHotkey}
              onChange={(globalToggleHotkey) => patchTrigger({ globalToggleHotkey })}
              validate={checkHotkey("globalToggleHotkey")}
            />
          </div>
          <div className="space-y-1.5">
            <label className="type-label block">先选词后翻译热键</label>
            <HotkeyInput
              ariaLabel="先选词后翻译热键"
              disabled={!config.trigger.enableSelectThenHotkey}
              value={config.trigger.selectThenHotkey}
              onChange={(selectThenHotkey) => patchTrigger({ selectThenHotkey })}
              validate={checkHotkey("selectThenHotkey")}
            />
          </div>
          <div className="space-y-1.5">
            <div className="flex justify-between text-[12.5px]">
              <span className="font-medium" style={{ color: "var(--text)" }}>最小拖拽触发阈值</span>
              <span className="tabular-nums font-medium" style={{ color: "var(--accent-text)" }}>
                {config.trigger.dragMinDistancePx}px
              </span>
            </div>
            <input
              type="range"
              min={4}
              max={24}
              step={1}
              value={config.trigger.dragMinDistancePx}
              onChange={(e) => patchTrigger({ dragMinDistancePx: Number(e.target.value) })}
              className="w-full accent-[var(--accent)] mt-2 cursor-pointer"
            />
          </div>
        </div>
      </section>

      {/* Section 2: Bidirectional Smart Language Routing */}
      <section className="crystal-surface p-5 space-y-4">
        <div className="flex items-center gap-2">
          <ArrowLeftRight size={15} style={{ color: "var(--accent-text)" }} />
          <h2 className="type-section-title">智能双向语言路由（简中 ⇄ 英文 / 繁体中文）</h2>
        </div>

        <div className="space-y-2">
          <label className="type-label block">选中「简体中文」时的默认目标</label>
          <SegmentedControl<SimplifiedTargetMode>
            fullWidth
            size="sm"
            value={config.routing.simplifiedTarget}
            onChange={(simplifiedTarget) => patchRouting({ simplifiedTarget })}
            options={[
              { value: "en", label: "译为英文（悬浮卡一键切繁体）" },
              { value: "zh-Hant", label: "转为繁体中文（悬浮卡一键切英文）" },
              { value: "both", label: "双栏同显（英文 + 繁体中文）" },
            ]}
          />
        </div>

        <div className="grid grid-cols-1 md:grid-cols-3 gap-4 pt-1">
          <div className="space-y-1.5">
            <label className="type-label block">选中「英文」时自动转为</label>
            <PortalSelect<AppConfig["routing"]["englishTarget"]>
              value={config.routing.englishTarget}
              onChange={(englishTarget) => patchRouting({ englishTarget })}
              options={[
                { value: "zh-Hans", label: "简体中文（推荐）" },
                { value: "zh-TW", label: "繁体中文（台湾正体）" },
                { value: "zh-HK", label: "繁体中文（香港繁体）" },
                { value: "zh-Hant", label: "通用繁体中文" },
              ]}
            />
          </div>

          <div className="space-y-1.5">
            <label className="type-label block">选中「繁体中文」时自动转为</label>
            <PortalSelect<AppConfig["routing"]["traditionalTarget"]>
              value={config.routing.traditionalTarget}
              onChange={(traditionalTarget) => patchRouting({ traditionalTarget })}
              options={[
                { value: "zh-Hans", label: "简体中文（推荐）" },
                { value: "en", label: "英文" },
              ]}
            />
          </div>

          <div className="space-y-1.5">
            <label className="type-label block">繁体中文地区标准</label>
            <PortalSelect<TraditionalVariant>
              value={config.routing.traditionalVariant}
              onChange={(traditionalVariant) => patchRouting({ traditionalVariant })}
              options={[
                { value: "zh-TW", label: "台湾正体（推荐）", description: "支持 鼠标→滑鼠 / 软件→軟體 等词汇本地化" },
                { value: "zh-HK", label: "香港繁体", description: "贴合香港日常用字与地区惯用词" },
                { value: "zh-Hant", label: "通用繁体（纯字形）", description: "仅转换繁简字形，不替换地区词汇" },
              ]}
            />
          </div>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-x-6">
          <SettingToggleRow
            icon={<ArrowLeftRight size={15} />}
            tone="success"
            title="简繁互转优先使用内嵌离线 OpenCC"
            description="纯 Rust 本地自动机 < 1ms 瞬时出结果，零网络延迟且完全免费"
            checked={config.routing.useOpenccForChineseConversion}
            onChange={(useOpenccForChineseConversion) =>
              patchRouting({ useOpenccForChineseConversion })
            }
          />
          <SettingToggleRow
            icon={<ArrowLeftRight size={15} />}
            title="启用两岸三地惯用词转换"
            description="开启后自动对应地区词库（如 鼠标⇄滑鼠、内存⇄記憶體、软件⇄軟體）"
            checked={config.routing.openccRegionalIdioms}
            onChange={(openccRegionalIdioms) => patchRouting({ openccRegionalIdioms })}
          />
        </div>
      </section>

      {/* Section 3: Capture Strategy & Blacklist */}
      <section className="crystal-surface p-5 space-y-4">
        <div className="flex items-center gap-2">
          <ClipboardCheck size={15} style={{ color: "var(--accent-text)" }} />
          <h2 className="type-section-title">底层取词策略与防打扰黑名单</h2>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="space-y-1.5">
            <label className="type-label block">全局取词管道</label>
            <PortalSelect<AppConfig["trigger"]["captureMethod"]>
              value={config.trigger.captureMethod}
              onChange={(captureMethod) => patchTrigger({ captureMethod })}
              options={[
                {
                  value: "uia_then_clipboard",
                  label: "UI Automation 优先 + 剪贴板回退（推荐）",
                  description: "现代应用 2-8ms 无剪贴板污染读取，老旧软件自动无缝回退",
                },
                {
                  value: "clipboard_only",
                  label: "统一使用剪贴板安全读取",
                  description: "兼容全部 Win32/PDF/Canvas 应用，并自动还原原剪贴板内容",
                },
              ]}
            />
          </div>

          <div className="flex flex-col justify-center">
            <SettingToggleRow
              icon={<ClipboardCheck size={15} />}
              title="回退复制后自动还原原剪贴板内容"
              description="不覆盖你之前复制的重要文字"
              checked={config.trigger.restoreClipboard}
              onChange={(restoreClipboard) => patchTrigger({ restoreClipboard })}
            />
          </div>
        </div>

        <SettingToggleRow
          icon={<ShieldBan size={15} />}
          tone="warning"
          title="全屏游戏或全屏演示时自动暂停划词"
          description="检测到非桌面全屏独占窗口时自动跳过触发，防止打扰游戏与放映"
          checked={config.trigger.disableInFullscreen}
          onChange={(disableInFullscreen) => patchTrigger({ disableInFullscreen })}
        />

        <div className="space-y-2 pt-1">
          <label className="type-label block">应用进程黑名单（以下程序前台时不响应划词）</label>
          <div className="flex flex-wrap gap-1.5">
            {config.trigger.blacklistProcesses.map((proc) => (
              <span
                key={proc}
                className="inline-flex items-center gap-1.5 px-2.5 py-1 text-[12px] font-medium"
                style={{
                  borderRadius: "var(--r-pill)",
                  background: "color-mix(in srgb, var(--card-solid) 68%, transparent)",
                  border: "1px solid var(--line)",
                  color: "var(--text2)",
                }}
              >
                <span className="font-mono">{proc}</span>
                <button
                  type="button"
                  onClick={() => removeBlacklist(proc)}
                  className="cursor-pointer hover:text-[var(--danger)]"
                >
                  <X size={12} />
                </button>
              </span>
            ))}
          </div>
          <div className="flex items-center gap-2 max-w-md pt-1">
            <input
              type="text"
              value={newBlacklistProc}
              onChange={(e) => setNewBlacklistProc(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  addBlacklist();
                }
              }}
              placeholder="输入进程名，例如 Photoshop.exe"
              className="crystal-input font-mono flex-1"
            />
            <Button size="md" variant="secondary" icon={<Plus size={13} />} onClick={addBlacklist}>
              加入黑名单
            </Button>
          </div>
        </div>
      </section>
    </div>
  );
};
