import React, { useEffect, useRef, useState } from "react";
import { Check, Palette } from "lucide-react";
import { AppearanceConfig } from "../../lib/types";
import { Button } from "./Button";
import { SettingRow, SettingToggleRow } from "./SettingRow";
import { isHexColor, WaitingLight } from "./WaitingLight";

const COLORS = [
  { value: "colorful", label: "彩色" },
  { value: "#2fa89a", label: "青色" },
  { value: "#3b82f6", label: "蓝色" },
  { value: "#8b5cf6", label: "紫色" },
  { value: "#ec4899", label: "粉色" },
  { value: "#f97316", label: "橙色" },
];
const COLORFUL =
  "conic-gradient(var(--light-1), var(--light-7), var(--light-3), var(--light-2), var(--light-5), var(--light-8), var(--light-1))";

interface WaitingLightSettingsProps {
  appearance: AppearanceConfig;
  onChange: (partial: Partial<AppearanceConfig>) => void;
}

export const WaitingLightSettings: React.FC<WaitingLightSettingsProps> = ({ appearance, onChange }) => {
  const { waitingLight, waitingLightColor } = appearance;
  const [playing, setPlaying] = useState(false);
  const color = isHexColor(waitingLightColor) ? waitingLightColor.toLowerCase() : "colorful";
  const custom = !COLORS.some((c) => c.value === color);
  const shownColor = useRef(color);

  // A new color shows itself once
  useEffect(() => {
    if (shownColor.current === color) return;
    shownColor.current = color;
    setPlaying(true);
  }, [color]);

  useEffect(() => {
    if (!playing) return;
    const timer = window.setTimeout(() => setPlaying(false), 2000);
    return () => window.clearTimeout(timer);
  }, [playing, color]);

  return (
    <>
      <SettingToggleRow
        title="翻译时显示光圈"
        description="悬浮卡、练习框和试译的边框上会有光转一圈；直接替换原文时没有窗口，所以没有光"
        checked={waitingLight}
        onChange={(next) => {
          onChange({ waitingLight: next });
          setPlaying(next);
        }}
      />
      {waitingLight && (
        <>
          <SettingRow title="光圈颜色">
            <div className="flex items-center gap-2">
              {COLORS.map((c) => (
                <button
                  key={c.value}
                  type="button"
                  title={c.label}
                  aria-label={c.label}
                  aria-pressed={color === c.value}
                  onClick={() => onChange({ waitingLightColor: c.value })}
                  className="light-swatch"
                  style={{ background: c.value === "colorful" ? COLORFUL : c.value }}
                >
                  {color === c.value && <Check size={14} strokeWidth={3} />}
                </button>
              ))}
              <label
                className="light-swatch"
                data-selected={custom}
                title="自己选颜色"
                style={{ background: custom ? color : "var(--bg-subtle)", color: custom ? undefined : "var(--text2)" }}
              >
                {custom ? <Check size={14} strokeWidth={3} /> : <Palette size={14} />}
                <input
                  type="color"
                  aria-label="自己选颜色"
                  value={custom ? color : "#579e95"}
                  onChange={(e) => onChange({ waitingLightColor: e.target.value })}
                />
              </label>
            </div>
          </SettingRow>
          <div className="setting-row py-3">
            <div
              className="relative flex items-center justify-between gap-4 px-4 py-4"
              style={{ borderRadius: "var(--r-card)", border: "1px solid var(--line)" }}
            >
              <span className="type-body">翻译时，边框上的光就是这个样子</span>
              <Button size="sm" onClick={() => setPlaying(true)}>
                看看效果
              </Button>
              <WaitingLight active={playing} radius="var(--r-card)" appearance={appearance} />
            </div>
          </div>
        </>
      )}
    </>
  );
};
