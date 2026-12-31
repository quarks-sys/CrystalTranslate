import React from "react";
import { AppearanceConfig } from "../../lib/types";

interface AmbientCanvasProps {
  appearance: AppearanceConfig;
}

/**
 * Crystal UI Spec 2.1 · 5-Orb Ambient Refraction Canvas + Custom Wallpaper Layer
 * Ensures Liquid Glass always has rich low-saturation ambient light behind it to refract.
 */
export const AmbientCanvas: React.FC<AmbientCanvasProps> = ({ appearance }) => {
  const wp = appearance.customWallpaper;

  return (
    <div
      aria-hidden="true"
      className="fixed inset-0 -z-10 overflow-hidden pointer-events-none"
      style={{ background: "var(--bg)" }}
    >
      {wp ? (
        <>
          <div
            className="absolute inset-0 bg-center bg-cover"
            style={{
              backgroundImage: `url(${wp.dataUrl})`,
              opacity: wp.opacity,
              filter: `blur(${wp.blur}px) brightness(${wp.brightness}) saturate(${wp.saturation})`,
              transform: `translate(${wp.offsetX}%, ${wp.offsetY}%) scale(${wp.scale}) scaleX(${
                wp.flipX ? -1 : 1
              })`,
            }}
          />
          <div
            className="absolute inset-0"
            style={{
              background: "var(--bg)",
              opacity: wp.veilOpacity,
            }}
          />
        </>
      ) : (
        <>
          {/* 5-Orb Low-Saturation Ambient Canvas */}
          <div
            className="orb-animate-a absolute -top-28 -left-24 w-[520px] h-[520px] rounded-full blur-[90px]"
            style={{ background: "var(--orb-1)" }}
          />
          <div
            className="orb-animate-b absolute top-12 right-[-90px] w-[480px] h-[480px] rounded-full blur-[96px]"
            style={{ background: "var(--orb-2)" }}
          />
          <div
            className="orb-animate-c absolute bottom-[-120px] left-[22%] w-[460px] h-[460px] rounded-full blur-[100px]"
            style={{ background: "var(--orb-3)" }}
          />
          <div
            className="orb-animate-a absolute top-[38%] left-[44%] w-[360px] h-[360px] rounded-full blur-[95px]"
            style={{ background: "var(--orb-4)" }}
          />
          <div
            className="orb-animate-b absolute bottom-[-80px] right-[12%] w-[420px] h-[420px] rounded-full blur-[90px]"
            style={{ background: "var(--orb-5)" }}
          />
        </>
      )}
    </div>
  );
};
