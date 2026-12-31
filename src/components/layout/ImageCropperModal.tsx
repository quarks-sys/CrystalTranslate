import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  FlipHorizontal2,
  Grid3x3,
  RotateCcw,
  SlidersHorizontal,
  X,
  ZoomIn,
} from "lucide-react";
import { CustomImageAdjustments } from "../../lib/types";
import { Button } from "../ui/Button";

interface ImageCropperModalProps {
  open: boolean;
  title: string;
  aspectRatio: number; // e.g. 16/9 for wallpaper, 3.4 for banner
  initial: CustomImageAdjustments;
  onClose: () => void;
  onApply: (next: CustomImageAdjustments) => void;
}

/**
 * Crystal UI Spec 2.3 · Interactive Canvas Crop & Atmosphere Color Workbench
 * Supports drag framing, wheel zoom, horizontal flip, rule-of-thirds, blur/opacity/brightness/saturation/veil.
 */
export const ImageCropperModal: React.FC<ImageCropperModalProps> = ({
  open,
  title,
  aspectRatio,
  initial,
  onClose,
  onApply,
}) => {
  const [adj, setAdj] = useState<CustomImageAdjustments>(initial);
  const [showGrid, setShowGrid] = useState(true);
  const draggingRef = useRef<{ startX: number; startY: number; ox: number; oy: number } | null>(
    null
  );

  useEffect(() => {
    if (open) setAdj(initial);
  }, [open, initial]);

  if (!open) return null;

  const handleMouseDown = (e: React.MouseEvent) => {
    draggingRef.current = {
      startX: e.clientX,
      startY: e.clientY,
      ox: adj.offsetX,
      oy: adj.offsetY,
    };
  };

  const handleMouseMove = (e: React.MouseEvent) => {
    if (!draggingRef.current) return;
    const dx = ((e.clientX - draggingRef.current.startX) / 420) * 100;
    const dy = ((e.clientY - draggingRef.current.startY) / 220) * 100;
    setAdj((prev) => ({
      ...prev,
      offsetX: Math.max(-45, Math.min(45, draggingRef.current!.ox + dx)),
      offsetY: Math.max(-45, Math.min(45, draggingRef.current!.oy + dy)),
    }));
  };

  const handleMouseUp = () => {
    draggingRef.current = null;
  };

  const handleWheel = (e: React.WheelEvent) => {
    e.preventDefault();
    const delta = e.deltaY < 0 ? 0.06 : -0.06;
    setAdj((prev) => ({
      ...prev,
      scale: Number(Math.max(1, Math.min(2.6, prev.scale + delta)).toFixed(2)),
    }));
  };

  const resetAdjustments = () => {
    setAdj((prev) => ({
      ...prev,
      scale: 1,
      offsetX: 0,
      offsetY: 0,
      flipX: false,
      blur: 0,
      opacity: 0.9,
      brightness: 1,
      saturation: 1,
      veilOpacity: 0.25,
    }));
  };

  return createPortal(
    <div
      className="fixed inset-0 z-[9999] flex items-center justify-center p-6"
      style={{ background: "rgba(12, 12, 18, 0.45)", backdropFilter: "blur(6px)" }}
      onMouseMove={handleMouseMove}
      onMouseUp={handleMouseUp}
    >
      <div
        className="crystal-popover animate-card-in w-full max-w-[640px] overflow-hidden flex flex-col"
        style={{ borderRadius: "var(--r-card)" }}
      >
        {/* Header */}
        <div
          className="flex items-center justify-between px-5 py-3.5"
          style={{ borderBottom: "1px solid var(--line)" }}
        >
          <div className="flex items-center gap-2">
            <SlidersHorizontal size={15} style={{ color: "var(--accent-text)" }} />
            <span className="type-section-title">{title}</span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="w-7 h-7 flex items-center justify-center cursor-pointer hover:bg-[var(--accent-soft)]"
            style={{ borderRadius: "var(--r-pill)", color: "var(--text2)" }}
          >
            <X size={15} />
          </button>
        </div>

        {/* Interactive Crop Stage */}
        <div className="p-5 space-y-4">
          <div
            onMouseDown={handleMouseDown}
            onWheel={handleWheel}
            className="relative w-full overflow-hidden cursor-grab active:cursor-grabbing select-none"
            style={{
              aspectRatio: `${aspectRatio}`,
              maxHeight: 240,
              borderRadius: "calc(var(--r-card) - 4px)",
              background: "var(--bg)",
              border: "1px solid var(--line)",
            }}
          >
            <div
              className="absolute inset-0 bg-center bg-cover pointer-events-none"
              style={{
                backgroundImage: `url(${adj.dataUrl})`,
                opacity: adj.opacity,
                filter: `blur(${adj.blur}px) brightness(${adj.brightness}) saturate(${adj.saturation})`,
                transform: `translate(${adj.offsetX}%, ${adj.offsetY}%) scale(${adj.scale}) scaleX(${
                  adj.flipX ? -1 : 1
                })`,
              }}
            />
            <div
              className="absolute inset-0 pointer-events-none"
              style={{ background: "var(--bg)", opacity: adj.veilOpacity }}
            />
            {showGrid && (
              <div className="absolute inset-0 pointer-events-none grid grid-cols-3 grid-rows-3">
                {Array.from({ length: 9 }).map((_, idx) => (
                  <div
                    key={idx}
                    style={{ border: "0.5px solid rgba(255,255,255,0.28)" }}
                  />
                ))}
              </div>
            )}
          </div>

          {/* Quick Toolbar */}
          <div className="flex items-center justify-between gap-2">
            <span className="type-caption">拖拽构图，滚轮缩放视野</span>
            <div className="flex items-center gap-1.5">
              <Button
                size="xs"
                variant={adj.flipX ? "lavender" : "secondary"}
                icon={<FlipHorizontal2 size={13} />}
                onClick={() => setAdj((p) => ({ ...p, flipX: !p.flipX }))}
              >
                水平翻转
              </Button>
              <Button
                size="xs"
                variant={showGrid ? "lavender" : "secondary"}
                icon={<Grid3x3 size={13} />}
                onClick={() => setShowGrid((v) => !v)}
              >
                三分线
              </Button>
              <Button
                size="xs"
                variant="ghost"
                icon={<RotateCcw size={13} />}
                onClick={resetAdjustments}
              >
                重置
              </Button>
            </div>
          </div>

          {/* Atmosphere Sliders */}
          <div className="grid grid-cols-2 gap-x-5 gap-y-3 pt-1">
            {[
              {
                label: "缩放倍率",
                icon: <ZoomIn size={12} />,
                value: adj.scale,
                min: 1,
                max: 2.4,
                step: 0.05,
                display: `${adj.scale.toFixed(2)}x`,
                onChange: (v: number) => setAdj((p) => ({ ...p, scale: v })),
              },
              {
                label: "柔焦模糊",
                value: adj.blur,
                min: 0,
                max: 24,
                step: 1,
                display: `${adj.blur}px`,
                onChange: (v: number) => setAdj((p) => ({ ...p, blur: v })),
              },
              {
                label: "画面不透明度",
                value: adj.opacity,
                min: 0.2,
                max: 1,
                step: 0.02,
                display: `${Math.round(adj.opacity * 100)}%`,
                onChange: (v: number) => setAdj((p) => ({ ...p, opacity: v })),
              },
              {
                label: "护眼罩层 (Veil)",
                value: adj.veilOpacity,
                min: 0,
                max: 0.85,
                step: 0.02,
                display: `${Math.round(adj.veilOpacity * 100)}%`,
                onChange: (v: number) => setAdj((p) => ({ ...p, veilOpacity: v })),
              },
              {
                label: "明度微调",
                value: adj.brightness,
                min: 0.5,
                max: 1.4,
                step: 0.05,
                display: `${Math.round(adj.brightness * 100)}%`,
                onChange: (v: number) => setAdj((p) => ({ ...p, brightness: v })),
              },
              {
                label: "色彩饱和度",
                value: adj.saturation,
                min: 0.2,
                max: 1.6,
                step: 0.05,
                display: `${Math.round(adj.saturation * 100)}%`,
                onChange: (v: number) => setAdj((p) => ({ ...p, saturation: v })),
              },
            ].map((s) => (
              <div key={s.label} className="space-y-1">
                <div className="flex items-center justify-between text-[12px]">
                  <span style={{ color: "var(--text2)" }}>{s.label}</span>
                  <span
                    className="font-medium tabular-nums"
                    style={{ color: "var(--accent-text)" }}
                  >
                    {s.display}
                  </span>
                </div>
                <input
                  type="range"
                  min={s.min}
                  max={s.max}
                  step={s.step}
                  value={s.value}
                  onChange={(e) => s.onChange(Number(e.target.value))}
                  className="w-full accent-[var(--accent)] cursor-pointer"
                />
              </div>
            ))}
          </div>
        </div>

        {/* Footer */}
        <div
          className="flex items-center justify-end gap-2 px-5 py-3.5"
          style={{ borderTop: "1px solid var(--line)" }}
        >
          <Button variant="secondary" onClick={onClose}>
            取消
          </Button>
          <Button variant="primary" onClick={() => onApply(adj)}>
            应用视觉调色
          </Button>
        </div>
      </div>
    </div>,
    document.body
  );
};
