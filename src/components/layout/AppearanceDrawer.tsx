import React, { useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  Check,
  ImagePlus,
  Layers,
  Moon,
  Palette,
  RotateCcw,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { AppearanceConfig, CustomImageAdjustments, GlassScope, RadiusMode } from "../../lib/types";
import { DEFAULT_APPEARANCE, THEME_PRESETS, getThemePreset } from "../../lib/themes";
import { Button } from "../ui/Button";
import { Switch } from "../ui/Switch";
import { SegmentedControl } from "../ui/SegmentedControl";
import { ImageCropperModal } from "./ImageCropperModal";

interface AppearanceDrawerProps {
  open: boolean;
  appearance: AppearanceConfig;
  onChange: (next: AppearanceConfig) => void;
  onClose: () => void;
}

/**
 * Crystal UI Spec 2.3 · Slide-over Appearance Studio Drawer
 * Fixed top real-time preview card + independently scrollable tuning area.
 */
export const AppearanceDrawer: React.FC<AppearanceDrawerProps> = ({
  open,
  appearance,
  onChange,
  onClose,
}) => {
  const wallpaperInputRef = useRef<HTMLInputElement>(null);
  const bannerInputRef = useRef<HTMLInputElement>(null);
  const [cropTarget, setCropTarget] = useState<{
    kind: "wallpaper" | "banner";
    initial: CustomImageAdjustments;
  } | null>(null);

  if (!open) return null;

  const activePreset = getThemePreset(appearance.themeId);

  const patch = (partial: Partial<AppearanceConfig>) => {
    onChange({ ...appearance, ...partial });
  };

  const handleFileSelect = (kind: "wallpaper" | "banner", file?: File) => {
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result !== "string") return;
      const base: CustomImageAdjustments = {
        dataUrl: reader.result,
        scale: 1,
        offsetX: 0,
        offsetY: 0,
        flipX: false,
        blur: kind === "wallpaper" ? 4 : 0,
        opacity: kind === "wallpaper" ? 0.72 : 0.95,
        brightness: 1,
        saturation: 0.95,
        veilOpacity: kind === "wallpaper" ? 0.36 : 0.08,
      };
      setCropTarget({ kind, initial: base });
    };
    reader.readAsDataURL(file);
  };

  return createPortal(
    <>
      <div
        className="fixed inset-0 z-[9990] flex justify-end"
        style={{ background: "rgba(12, 12, 18, 0.36)", backdropFilter: "blur(4px)" }}
        onClick={onClose}
      >
        <div
          className="crystal-popover animate-drawer-in h-full w-[420px] max-w-[92vw] flex flex-col"
          style={{
            borderRadius: "var(--r-card) 0 0 var(--r-card)",
            borderRight: "none",
          }}
          onClick={(e) => e.stopPropagation()}
        >
          {/* Drawer Header */}
          <div
            className="flex items-center justify-between px-5 py-3.5 shrink-0"
            style={{ borderBottom: "1px solid var(--line)" }}
          >
            <div className="flex items-center gap-2">
              <Palette size={15} style={{ color: "var(--accent-text)" }} />
              <span className="type-section-title">外观与液态玻璃工作室</span>
            </div>
            <div className="flex items-center gap-1">
              <Button
                size="xs"
                variant="ghost"
                icon={<RotateCcw size={13} />}
                onClick={() => onChange({ ...DEFAULT_APPEARANCE })}
              >
                还原默认
              </Button>
              <button
                type="button"
                onClick={onClose}
                className="w-7 h-7 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
                style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
                aria-label="关闭抽屉"
              >
                <X size={15} />
              </button>
            </div>
          </div>

          {/* Fixed Top Live Optical Preview Card */}
          <div
            className="px-5 py-4 shrink-0"
            style={{ borderBottom: "1px solid var(--line-subtle)" }}
          >
            <div
              className="relative overflow-hidden p-4"
              style={{
                borderRadius: "var(--r-card)",
                background: "var(--bg)",
                border: "1px solid var(--line)",
              }}
            >
              <div
                className="absolute -top-8 -left-6 w-28 h-28 rounded-full blur-2xl"
                style={{ background: "var(--orb-1)" }}
              />
              <div
                className="absolute -bottom-8 right-2 w-28 h-28 rounded-full blur-2xl"
                style={{ background: "var(--orb-2)" }}
              />
              <div className="crystal-surface relative p-3.5 space-y-2.5">
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <span
                      className="w-2.5 h-2.5 rounded-full"
                      style={{ background: "var(--accent)" }}
                    />
                    <span className="text-[12.5px] font-semibold" style={{ color: "var(--text)" }}>
                      {activePreset.name} · 实时光学预览
                    </span>
                  </div>
                  <span
                    className="text-[11px] font-medium px-2 py-0.5"
                    style={{
                      borderRadius: "var(--r-pill)",
                      background: "var(--accent-soft)",
                      color: "var(--accent-text)",
                    }}
                  >
                    {appearance.glassEnabled
                      ? `玻璃 ${Math.round(appearance.glassOpacity * 100)}%`
                      : "柔雾实底"}
                  </span>
                </div>
                <p className="text-[12px]" style={{ color: "var(--text2)" }}>
                  一色拆三用自动计算 WCAG 对比度，保证浅色无死白框、深色文字通透清晰。
                </p>
                <div className="flex items-center gap-2 pt-0.5">
                  <Button size="xs" variant="primary">
                    主操作按钮
                  </Button>
                  <Button size="xs" variant="secondary">
                    次级按钮
                  </Button>
                </div>
              </div>
            </div>
          </div>

          {/* Independently Scrollable Tuning Area */}
          <div className="crystal-scroll flex-1 overflow-y-auto px-5 py-4 space-y-6">
            {/* Dark Mode & Theme Matrix */}
            <section className="space-y-3">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Moon size={14} style={{ color: "var(--accent-text)" }} />
                  <span className="type-label">深色护眼模式</span>
                </div>
                <Switch
                  checked={appearance.darkMode}
                  onChange={(darkMode) => patch({ darkMode })}
                />
              </div>

              <div className="grid grid-cols-2 gap-2">
                {THEME_PRESETS.map((preset) => {
                  const selected = appearance.themeId === preset.id;
                  const swatchBg = appearance.darkMode ? preset.dark.bg : preset.light.bg;
                  return (
                    <button
                      key={preset.id}
                      type="button"
                      onClick={() =>
                        patch({
                          themeId: preset.id,
                          darkMode:
                            preset.id === "obsidian-care" ? true : appearance.darkMode,
                          customAccentHex: null,
                        })
                      }
                      className="flex items-center gap-2.5 p-2.5 text-left cursor-pointer transition-all"
                      style={{
                        borderRadius: "var(--r-input)",
                        background: selected
                          ? "var(--accent-soft)"
                          : "color-mix(in srgb, var(--card-solid) 52%, transparent)",
                        border: selected
                          ? "1px solid var(--accent)"
                          : "1px solid var(--line)",
                      }}
                    >
                      <span
                        className="w-7 h-7 rounded-lg shrink-0 flex items-center justify-center relative overflow-hidden"
                        style={{
                          background: swatchBg,
                          border: "1px solid var(--line)",
                        }}
                      >
                        <span
                          className="w-3.5 h-3.5 rounded-full"
                          style={{ background: preset.accentHex }}
                        />
                        {selected && (
                          <Check
                            size={11}
                            className="absolute text-white drop-shadow"
                          />
                        )}
                      </span>
                      <div className="min-w-0">
                        <div className="text-[12px] font-semibold truncate" style={{ color: "var(--text)" }}>
                          {preset.name}
                        </div>
                        <div className="text-[10.5px] truncate" style={{ color: "var(--text3)" }}>
                          {preset.category === "neutral" ? "中性艺术" : "情感治愈"}
                        </div>
                      </div>
                    </button>
                  );
                })}
              </div>

              {/* Custom HEX Accent Derivation */}
              <div
                className="flex items-center justify-between gap-3 px-3 py-2.5"
                style={{
                  borderRadius: "var(--r-input)",
                  background: "color-mix(in srgb, var(--card-solid) 52%, transparent)",
                  border: "1px solid var(--line)",
                }}
              >
                <div>
                  <div className="type-label">自定义主题色（一色拆三用）</div>
                  <div className="type-caption">自动派生氛围色、主按钮与可读文字色</div>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    type="color"
                    value={appearance.customAccentHex || activePreset.accentHex}
                    onChange={(e) => patch({ customAccentHex: e.target.value })}
                    className="w-7 h-7 rounded-lg border-0 bg-transparent cursor-pointer"
                  />
                  {appearance.customAccentHex && (
                    <Button
                      size="xs"
                      variant="ghost"
                      onClick={() => patch({ customAccentHex: null })}
                    >
                      重置
                    </Button>
                  )}
                </div>
              </div>
            </section>

            {/* Orthogonal Liquid Glass Controls */}
            <section className="space-y-3">
              <div className="flex items-center justify-between">
                <div className="flex items-center gap-2">
                  <Layers size={14} style={{ color: "var(--accent-text)" }} />
                  <span className="type-label">正交液态玻璃材质</span>
                </div>
                <Switch
                  checked={appearance.glassEnabled}
                  onChange={(glassEnabled) => patch({ glassEnabled })}
                />
              </div>

              {appearance.glassEnabled && (
                <div className="space-y-3 pl-1">
                  <div className="space-y-1.5">
                    <div className="type-caption">玻璃作用范围</div>
                    <SegmentedControl<GlassScope>
                      fullWidth
                      size="xs"
                      value={appearance.glassScope}
                      onChange={(glassScope) => patch({ glassScope })}
                      options={[
                        { value: "all", label: "全局卡片与窗口框架" },
                        { value: "chrome", label: "仅标题栏与侧栏" },
                      ]}
                    />
                  </div>

                  <div className="space-y-1">
                    <div className="flex justify-between text-[12px]">
                      <span style={{ color: "var(--text2)" }}>玻璃填充不透明度（建议 28%–42%）</span>
                      <span className="font-medium tabular-nums" style={{ color: "var(--accent-text)" }}>
                        {Math.round(appearance.glassOpacity * 100)}%
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0.14}
                      max={0.82}
                      step={0.02}
                      value={appearance.glassOpacity}
                      onChange={(e) => patch({ glassOpacity: Number(e.target.value) })}
                      className="w-full accent-[var(--accent)] cursor-pointer"
                    />
                  </div>

                  <div className="space-y-1">
                    <div className="flex justify-between text-[12px]">
                      <span style={{ color: "var(--text2)" }}>背景高斯模糊半径</span>
                      <span className="font-medium tabular-nums" style={{ color: "var(--accent-text)" }}>
                        {appearance.glassBlur}px
                      </span>
                    </div>
                    <input
                      type="range"
                      min={8}
                      max={32}
                      step={1}
                      value={appearance.glassBlur}
                      onChange={(e) => patch({ glassBlur: Number(e.target.value) })}
                      className="w-full accent-[var(--accent)] cursor-pointer"
                    />
                  </div>
                </div>
              )}
            </section>

            {/* Radius Geometry & Motion */}
            <section className="space-y-3">
              <div className="space-y-1.5">
                <div className="type-label">圆角几何风格</div>
                <SegmentedControl<RadiusMode>
                  fullWidth
                  size="xs"
                  value={appearance.radiusMode}
                  onChange={(radiusMode) => patch({ radiusMode })}
                  options={[
                    { value: "refined", label: "精致利落 (16px / 11px)" },
                    { value: "rounded", label: "圆润治愈 (22px / 胶囊)" },
                  ]}
                />
              </div>

              <div className="flex items-center justify-between pt-1">
                <div className="flex items-center gap-2">
                  <Sparkles size={14} style={{ color: "var(--accent-text)" }} />
                  <span className="type-label">主题氛围光斑微动效</span>
                </div>
                <Switch
                  checked={appearance.motionEnabled}
                  onChange={(motionEnabled) => patch({ motionEnabled })}
                />
              </div>

              <div className="space-y-1">
                <div className="flex justify-between text-[12px]">
                  <span style={{ color: "var(--text2)" }}>横幅羽化融合度</span>
                  <span className="font-medium tabular-nums" style={{ color: "var(--accent-text)" }}>
                    {appearance.bannerFeather}%
                  </span>
                </div>
                <input
                  type="range"
                  min={30}
                  max={65}
                  step={1}
                  value={appearance.bannerFeather}
                  onChange={(e) => patch({ bannerFeather: Number(e.target.value) })}
                  className="w-full accent-[var(--accent)] cursor-pointer"
                />
              </div>
            </section>

            {/* Custom Wallpaper & Banner Uploaders */}
            <section className="space-y-2.5 pb-4">
              <div className="type-label">自定义底图与横幅（带裁剪调色台）</div>

              <input
                ref={wallpaperInputRef}
                type="file"
                accept="image/*"
                className="hidden"
                onChange={(e) => {
                  handleFileSelect("wallpaper", e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
              <input
                ref={bannerInputRef}
                type="file"
                accept="image/*"
                className="hidden"
                onChange={(e) => {
                  handleFileSelect("banner", e.target.files?.[0]);
                  e.target.value = "";
                }}
              />

              <div className="flex items-center justify-between gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<ImagePlus size={13} />}
                  onClick={() => wallpaperInputRef.current?.click()}
                  className="flex-1"
                >
                  {appearance.customWallpaper ? "更换背景壁纸" : "上传背景壁纸"}
                </Button>
                {appearance.customWallpaper && (
                  <Button
                    size="sm"
                    variant="danger"
                    icon={<Trash2 size={13} />}
                    onClick={() => patch({ customWallpaper: null })}
                  />
                )}
              </div>

              <div className="flex items-center justify-between gap-2">
                <Button
                  size="sm"
                  variant="secondary"
                  icon={<ImagePlus size={13} />}
                  onClick={() => bannerInputRef.current?.click()}
                  className="flex-1"
                >
                  {appearance.customBanner ? "更换工作台横幅" : "上传工作台横幅"}
                </Button>
                {appearance.customBanner && (
                  <Button
                    size="sm"
                    variant="danger"
                    icon={<Trash2 size={13} />}
                    onClick={() => patch({ customBanner: null })}
                  />
                )}
              </div>
            </section>
          </div>
        </div>
      </div>

      {cropTarget && (
        <ImageCropperModal
          open
          title={cropTarget.kind === "wallpaper" ? "背景壁纸裁剪与氛围调色" : "顶部横幅裁剪与氛围调色"}
          aspectRatio={cropTarget.kind === "wallpaper" ? 16 / 10 : 3.4}
          initial={cropTarget.initial}
          onClose={() => setCropTarget(null)}
          onApply={(next) => {
            if (cropTarget.kind === "wallpaper") {
              patch({ customWallpaper: next });
            } else {
              patch({ customBanner: next });
            }
            setCropTarget(null);
          }}
        />
      )}
    </>,
    document.body
  );
};
