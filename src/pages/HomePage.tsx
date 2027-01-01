import React, { useState } from "react";
import { ChevronRight } from "lucide-react";
import { AppConfig, HoldTriggerKey, SimplifiedTargetMode } from "../lib/types";
import { CHINESE_TARGETS, HOLD_KEY_OPTIONS } from "../lib/defaults";
import { PracticeBox } from "../components/home/PracticeBox";
import { RecentList } from "../components/home/RecentList";
import { Button } from "../components/ui/Button";
import { PortalSelect } from "../components/ui/PortalSelect";
import { SegmentedControl } from "../components/ui/SegmentedControl";
import { SettingRow, SettingToggleRow } from "../components/ui/SettingRow";

interface HomePageProps {
  config: AppConfig;
  onUpdateConfig: (next: AppConfig) => void;
  onToggleEnabled: (enabled: boolean) => void;
  onOpenAdvanced: () => void;
  onOpenHistory: () => void;
  onOpenDiagnosis: () => void;
  onToast: (message: string, tone?: "accent" | "success" | "warning" | "danger") => void;
}

export const HomePage: React.FC<HomePageProps> = ({
  config,
  onUpdateConfig,
  onToggleEnabled,
  onOpenAdvanced,
  onOpenHistory,
  onOpenDiagnosis,
  onToast,
}) => {
  const { trigger, routing, general } = config;
  const [practising, setPractising] = useState(!general.onboarded);

  const markOnboarded = () => {
    if (!general.onboarded) onUpdateConfig({ ...config, general: { ...general, onboarded: true } });
  };
  const patchRouting = (partial: Partial<AppConfig["routing"]>) =>
    onUpdateConfig({ ...config, routing: { ...routing, ...partial } });

  return (
    <div className="space-y-4 pb-6">
      <h1 className="type-page-title">选中文字，按一下快捷键，原地变成译文</h1>

      <section className="crystal-surface px-5 py-1">
        <SettingToggleRow
          title="划词翻译"
          description={
            trigger.enabled ? "已开启，在所有软件里都能用" : "已暂停，按快捷键不会有反应"
          }
          checked={trigger.enabled}
          onChange={onToggleEnabled}
        />
      </section>

      {practising && (
        <PracticeBox
          config={config}
          onLearned={markOnboarded}
          onClose={() => {
            markOnboarded();
            setPractising(false);
          }}
        />
      )}

      <section className="crystal-surface px-5 py-1">
        {!practising && (
          <SettingRow title="练习" description="用一句话试试怎么翻译">
            <Button size="sm" onClick={() => setPractising(true)}>
              再练一次
            </Button>
          </SettingRow>
        )}
        <SettingRow
          title="快捷键"
          description={trigger.undoHotkey ? `翻译后按 ${trigger.undoHotkey} 变回原文` : undefined}
        >
          <PortalSelect<HoldTriggerKey>
            className="w-[240px]!"
            value={trigger.holdKey}
            onChange={(holdKey) => onUpdateConfig({ ...config, trigger: { ...trigger, holdKey } })}
            // The second trigger key is taken; the same key cannot mean two languages
            options={HOLD_KEY_OPTIONS.filter((o) => o.value !== trigger.secondaryHoldKey)}
          />
        </SettingRow>
        <SettingRow title="中文翻译成">
          <PortalSelect<SimplifiedTargetMode>
            className="w-[240px]!"
            // "both" only adds Traditional Chinese to the floating card; in place it is English
            value={routing.simplifiedTarget === "both" ? "en" : routing.simplifiedTarget}
            onChange={(simplifiedTarget) => patchRouting({ simplifiedTarget })}
            options={CHINESE_TARGETS}
          />
        </SettingRow>
        <SettingRow title="外文翻译成">
          <SegmentedControl<"zh-Hans" | "zh-Hant">
            value={routing.englishTarget === "zh-Hans" ? "zh-Hans" : "zh-Hant"}
            onChange={(englishTarget) => patchRouting({ englishTarget })}
            options={[
              { value: "zh-Hans", label: "简体中文" },
              { value: "zh-Hant", label: "繁体中文" },
            ]}
          />
        </SettingRow>
        <SettingToggleRow
          title="开机自动启动"
          checked={general.autostart}
          onChange={(autostart) => onUpdateConfig({ ...config, general: { ...general, autostart } })}
        />
      </section>

      <RecentList saveHistory={general.saveHistory} onShowAll={onOpenHistory} onToast={onToast} />

      <div className="flex justify-center gap-2">
        <Button variant="ghost" size="sm" onClick={onOpenDiagnosis}>
          按了没反应？
        </Button>
        <Button variant="ghost" size="sm" onClick={onOpenAdvanced}>
          <span className="inline-flex items-center gap-1">
            高级设置 <ChevronRight size={14} />
          </span>
        </Button>
      </div>
    </div>
  );
};
