import React, { useState } from "react";
import { Plus, X } from "lucide-react";
import {
  AppConfig,
  HoldTriggerKey,
  TargetLang,
  TraditionalVariant,
} from "../lib/types";
import { canTapHoldKey, formatHoldKeyLabel, HOLD_KEY_OPTIONS } from "../lib/defaults";
import { SettingRangeRow, SettingRow, SettingToggleRow } from "../components/ui/SettingRow";
import { PortalSelect } from "../components/ui/PortalSelect";
import { Button } from "../components/ui/Button";
import { HotkeyInput } from "../components/ui/HotkeyInput";

const COMMON_SHORTCUTS = ["C", "V", "X", "A", "S", "Y", "F", "P", "N", "W", "T"].map((k) => `Ctrl+${k}`);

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
  const { secondaryHoldKey, secondaryTarget, tapHoldKeyTranslate, directReplace } = config.trigger;
  const secondaryOn = secondaryHoldKey !== "none";
  const secondaryLabel = formatHoldKeyLabel(secondaryHoldKey);
  const tapLabels = [
    canTapHoldKey(config.trigger.holdKey) && holdKeyLabel,
    secondaryOn && canTapHoldKey(secondaryHoldKey) && secondaryLabel,
  ].filter(Boolean);
  const secondaryHelp = !secondaryOn
    ? "用另一个键直接翻译成指定语言，例如右 Alt 转繁体"
    : [
        canTapHoldKey(secondaryHoldKey) && tapHoldKeyTranslate
          ? `选中文字后，单按一下 ${secondaryLabel}`
          : `按住 ${secondaryLabel} 拖选文字，松手翻译`,
        secondaryHoldKey.startsWith("right_") && "只认键盘右边的那个键",
      ]
        .filter(Boolean)
        .join("；");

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
    <div className="space-y-4 pb-6">
      <div className="pb-2">
        <h1 className="type-page-title">划词与语言</h1>
        <p className="type-body mt-1">总开关、快捷键和翻译成什么语言在首页设置，这里是更细的选项</p>
      </div>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">触发方式</h2>
        {tapLabels.length > 0 && (
          <SettingToggleRow
            title={`选中文字后，单按一下 ${tapLabels.join(" 或 ")} 翻译`}
            description="刚选过文字才生效，长按和 Alt+Tab 等组合键不会触发"
            checked={tapHoldKeyTranslate}
            onChange={(tapHoldKeyTranslate) => patchTrigger({ tapHoldKeyTranslate })}
          />
        )}
        <SettingToggleRow
          title={`按住 ${holdKeyLabel} 拖选，松手翻译`}
          checked={config.trigger.enableDragSelect}
          onChange={(enableDragSelect) => patchTrigger({ enableDragSelect })}
        />
        <SettingRangeRow
          title="最小拖动距离"
          description="拖动超过这个距离才算选词，防止误触"
          min={4}
          max={24}
          step={1}
          value={config.trigger.dragMinDistancePx}
          onChange={(dragMinDistancePx) => patchTrigger({ dragMinDistancePx })}
        />
        <SettingToggleRow
          title={`按住 ${holdKeyLabel} 双击，翻译单词`}
          checked={config.trigger.enableDoubleClickSelect}
          onChange={(enableDoubleClickSelect) => patchTrigger({ enableDoubleClickSelect })}
        />
        <SettingToggleRow
          title="防止 Alt 误开菜单栏"
          description="Windows 里单按 Alt 会激活软件的菜单栏，开启后会拦住它"
          checked={config.trigger.suppressAltMenu}
          onChange={(suppressAltMenu) => patchTrigger({ suppressAltMenu })}
        />
        <SettingRow title="第二个触发键（可选）" description={secondaryHelp}>
          <div className="flex items-center gap-2">
            {secondaryOn && (
              <PortalSelect<TargetLang>
                className="w-[128px]!"
                value={secondaryTarget}
                onChange={(secondaryTarget) => patchTrigger({ secondaryTarget })}
                options={[
                  { value: "zh-TW", label: "繁体" },
                  { value: "en", label: "英文" },
                  { value: "zh-Hans", label: "简体" },
                  // Two languages at once only fit on the floating card
                  ...(!directReplace || secondaryTarget === "both"
                    ? [{ value: "both" as const, label: "英文 + 繁体" }]
                    : []),
                ]}
              />
            )}
            <PortalSelect<HoldTriggerKey | "none">
              className="w-[240px]!"
              value={secondaryHoldKey}
              onChange={(secondaryHoldKey) => patchTrigger({ secondaryHoldKey })}
              options={[
                { value: "none", label: "不启用" },
                ...HOLD_KEY_OPTIONS.filter((o) => o.value !== config.trigger.holdKey),
              ]}
            />
          </div>
        </SettingRow>
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">替换与查看</h2>
        <SettingToggleRow
          title="原地变成译文（推荐）"
          description="像输入法一样直接改写选中的文字；关闭后改为弹出悬浮卡"
          checked={config.trigger.directReplace}
          onChange={(directReplace) => patchTrigger({ directReplace })}
        />
        <SettingToggleRow
          title="替换后点鼠标右键撤回"
          description={`替换后 ${config.trigger.rightClickUndoWindowSecs} 秒内有效，开始打字就失效`}
          checked={config.trigger.rightClickUndoReplace}
          onChange={(rightClickUndoReplace) => patchTrigger({ rightClickUndoReplace })}
        />
        <SettingToggleRow
          title="用快捷键打开悬浮卡"
          description="适合网页等不能修改的文字：先选中，再按快捷键"
          checked={config.trigger.enableSelectThenHotkey}
          onChange={(enableSelectThenHotkey) => patchTrigger({ enableSelectThenHotkey })}
        />
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title">快捷键</h2>
        <p className="type-caption mt-1 pb-2">点一下输入框，再按新的快捷键。Esc 取消，退格键关闭这个快捷键。</p>
        <SettingRow title="撤回替换">
          <div className="w-[240px]">
            <HotkeyInput
              ariaLabel="撤回替换快捷键"
              value={config.trigger.undoHotkey}
              onChange={(undoHotkey) => patchTrigger({ undoHotkey })}
              validate={checkHotkey("undoHotkey")}
            />
          </div>
        </SettingRow>
        <SettingRow title="打开悬浮卡">
          <div className="w-[240px]">
            <HotkeyInput
              ariaLabel="打开悬浮卡快捷键"
              disabled={!config.trigger.enableSelectThenHotkey}
              value={config.trigger.selectThenHotkey}
              onChange={(selectThenHotkey) => patchTrigger({ selectThenHotkey })}
              validate={checkHotkey("selectThenHotkey")}
            />
          </div>
        </SettingRow>
        <SettingRow title="暂停或恢复划词翻译">
          <div className="w-[240px]">
            <HotkeyInput
              ariaLabel="暂停或恢复划词翻译快捷键"
              value={config.trigger.globalToggleHotkey}
              onChange={(globalToggleHotkey) => patchTrigger({ globalToggleHotkey })}
              validate={checkHotkey("globalToggleHotkey")}
            />
          </div>
        </SettingRow>
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">语言细节</h2>
        <SettingToggleRow
          title="悬浮卡同时显示英文和繁体"
          description="选中简体中文时生效，原地翻译不受影响"
          checked={config.routing.simplifiedTarget === "both"}
          onChange={(both) => patchRouting({ simplifiedTarget: both ? "both" : "en" })}
        />
        <SettingRow title="繁体中文翻译成">
          <PortalSelect<AppConfig["routing"]["traditionalTarget"]>
            className="w-[240px]!"
            value={config.routing.traditionalTarget}
            onChange={(traditionalTarget) => patchRouting({ traditionalTarget })}
            options={[
              { value: "zh-Hans", label: "简体中文（推荐）" },
              { value: "en", label: "英文" },
            ]}
          />
        </SettingRow>
        <SettingRow title="繁体用哪个地区的写法">
          <PortalSelect<TraditionalVariant>
            className="w-[240px]!"
            value={config.routing.traditionalVariant}
            onChange={(traditionalVariant) => patchRouting({ traditionalVariant })}
            options={[
              { value: "zh-TW", label: "台湾（推荐）", description: "词汇也会换，如 鼠标→滑鼠" },
              { value: "zh-HK", label: "香港", description: "使用香港常用字和词汇" },
              { value: "zh-Hant", label: "通用", description: "只换字形，不换词汇" },
            ]}
          />
        </SettingRow>
        <SettingToggleRow
          title="转换地区用词"
          description="简繁互转时同时换词，如 鼠标⇄滑鼠、内存⇄記憶體"
          checked={config.routing.openccRegionalIdioms}
          onChange={(openccRegionalIdioms) => patchRouting({ openccRegionalIdioms })}
        />
        <SettingToggleRow
          title="简繁互转在本机完成"
          description="使用内置的 OpenCC，不联网、免费、几乎没有等待"
          checked={config.routing.useOpenccForChineseConversion}
          onChange={(useOpenccForChineseConversion) => patchRouting({ useOpenccForChineseConversion })}
        />
      </section>

      <section className="crystal-surface px-5 pt-4 pb-1">
        <h2 className="type-section-title pb-2">取词与例外</h2>
        <SettingRow title="读取选中文字的方式" description="某个软件里取不到文字时，可以换成「只用剪贴板」">
          <PortalSelect<AppConfig["trigger"]["captureMethod"]>
            className="w-[240px]!"
            value={config.trigger.captureMethod}
            onChange={(captureMethod) => patchTrigger({ captureMethod })}
            options={[
              { value: "uia_then_clipboard", label: "自动（推荐）", description: "先直接读取，读不到再用剪贴板" },
              { value: "clipboard_only", label: "只用剪贴板", description: "兼容老软件和 PDF" },
            ]}
          />
        </SettingRow>
        <SettingToggleRow
          title="翻译后还原剪贴板"
          description="你之前复制的文字、图片和文件都会保留"
          checked={config.trigger.restoreClipboard}
          onChange={(restoreClipboard) => patchTrigger({ restoreClipboard })}
        />
        <SettingToggleRow
          title="全屏时自动暂停"
          description="玩游戏或放映时不会被打扰"
          checked={config.trigger.disableInFullscreen}
          onChange={(disableInFullscreen) => patchTrigger({ disableInFullscreen })}
        />
        <div className="setting-row py-3 space-y-3">
          <div>
            <div className="type-label">不触发的软件</div>
            <p className="type-caption mt-1">这些软件在前台时，划词不会有反应</p>
          </div>
          <div className="flex flex-wrap gap-1.5">
            {config.trigger.blacklistProcesses.map((proc) => (
              <span key={proc} className="crystal-tag">
                <span className="font-mono">{proc}</span>
                <button
                  type="button"
                  onClick={() => removeBlacklist(proc)}
                  className="cursor-pointer hover:text-[var(--danger)]"
                  aria-label={`移除 ${proc}`}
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
              placeholder="程序名，例如 Photoshop.exe"
              className="crystal-input font-mono flex-1"
            />
            <Button size="md" variant="secondary" icon={<Plus size={13} />} onClick={addBlacklist}>
              添加
            </Button>
          </div>
        </div>
      </section>
    </div>
  );
};
