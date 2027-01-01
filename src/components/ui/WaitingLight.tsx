import React, { useEffect, useState } from "react";
import { AppearanceConfig } from "../../lib/types";

/** With the fade-out this is one quick sweep: enough to notice, and out of the way again */
const MIN_SHOW_MS = 600;
/** Matches the opacity transition of `.waiting-light` */
const FADE_OUT_MS = 300;

export function isHexColor(value: string): boolean {
  return /^#[0-9a-f]{6}$/i.test(value);
}

interface WaitingLightProps {
  /** A translation is on its way. */
  active: boolean;
  /** Corner radius of the surface it runs around. */
  radius: string;
  appearance: AppearanceConfig;
}

/**
 * Colored light around the border of the nearest positioned parent while a translation is awaited.
 * It only decorates: the translation shows as soon as it is there, while the light finishes its sweep.
 * Nothing is left on the page when idle, so it costs nothing then.
 */
export const WaitingLight: React.FC<WaitingLightProps> = ({ active, radius, appearance }) => {
  const [phase, setPhase] = useState<"off" | "on" | "leaving">("off");
  const [paintedAt, setPaintedAt] = useState<number | null>(null);
  const wanted = active && appearance.waitingLight;

  useEffect(() => {
    if (wanted) setPhase("on");
  }, [wanted]);

  // Counted from the first frame on screen: a window that just opened can take a while to draw
  useEffect(() => {
    if (phase !== "on") return;
    const frame = requestAnimationFrame((now) => setPaintedAt(now));
    return () => {
      cancelAnimationFrame(frame);
      setPaintedAt(null);
    };
  }, [phase]);

  useEffect(() => {
    if (wanted || phase === "off") return;
    if (phase === "on" && paintedAt === null) return;
    const wait =
      phase === "on" ? Math.max(0, (paintedAt ?? 0) + MIN_SHOW_MS - performance.now()) : FADE_OUT_MS;
    const timer = window.setTimeout(() => setPhase(phase === "on" ? "leaving" : "off"), wait);
    return () => window.clearTimeout(timer);
  }, [wanted, phase, paintedAt]);

  if (phase === "off") return null;
  const tint = isHexColor(appearance.waitingLightColor) ? appearance.waitingLightColor : null;
  return (
    <div
      aria-hidden="true"
      className="waiting-light"
      data-leaving={phase === "leaving"}
      data-tinted={tint !== null}
      style={{ borderRadius: radius, ...(tint && { "--light-tint": tint }) } as React.CSSProperties}
    >
      <span className="waiting-light-glow" />
      <span className="waiting-light-edge" />
      <span className="waiting-light-bloom" />
    </div>
  );
};
