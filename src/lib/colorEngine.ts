/**
 * Crystal UI Spec · 一色拆三用（3-Role Accent Derivation）+ WCAG Relative Luminance
 */

export interface DerivedAccentTokens {
  accent: string;
  accentSoft: string;
  accentGlow: string;
  accentRing: string;
  accentFill: string;
  accentFillHover: string;
  accentBtnText: string;
  accentText: string;
}

function clamp(n: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, n));
}

export function hexToRgb(hex: string): { r: number; g: number; b: number } {
  const clean = hex.replace(/^#/, "").trim();
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.padEnd(6, "0").slice(0, 6);
  const num = parseInt(full, 16);
  if (Number.isNaN(num)) {
    return { r: 61, g: 107, b: 102 };
  }
  return {
    r: (num >> 16) & 255,
    g: (num >> 8) & 255,
    b: num & 255,
  };
}

export function rgbToHsl(
  r: number,
  g: number,
  b: number
): { h: number; s: number; l: number } {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  let h = 0;
  let s = 0;
  const l = (max + min) / 2;

  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    switch (max) {
      case rn:
        h = (gn - bn) / d + (gn < bn ? 6 : 0);
        break;
      case gn:
        h = (bn - rn) / d + 2;
        break;
      default:
        h = (rn - gn) / d + 4;
        break;
    }
    h *= 60;
  }

  return { h, s: s * 100, l: l * 100 };
}

export function hslToRgb(
  h: number,
  s: number,
  l: number
): { r: number; g: number; b: number } {
  const sn = clamp(s, 0, 100) / 100;
  const ln = clamp(l, 0, 100) / 100;
  const c = (1 - Math.abs(2 * ln - 1)) * sn;
  const hp = ((h % 360) + 360) % 360 / 60;
  const x = c * (1 - Math.abs((hp % 2) - 1));
  let r1 = 0;
  let g1 = 0;
  let b1 = 0;

  if (hp < 1) {
    [r1, g1, b1] = [c, x, 0];
  } else if (hp < 2) {
    [r1, g1, b1] = [x, c, 0];
  } else if (hp < 3) {
    [r1, g1, b1] = [0, c, x];
  } else if (hp < 4) {
    [r1, g1, b1] = [0, x, c];
  } else if (hp < 5) {
    [r1, g1, b1] = [x, 0, c];
  } else {
    [r1, g1, b1] = [c, 0, x];
  }

  const m = ln - c / 2;
  return {
    r: Math.round((r1 + m) * 255),
    g: Math.round((g1 + m) * 255),
    b: Math.round((b1 + m) * 255),
  };
}

export function rgbToHex(r: number, g: number, b: number): string {
  const toHex = (v: number) => clamp(Math.round(v), 0, 255).toString(16).padStart(2, "0");
  return `#${toHex(r)}${toHex(g)}${toHex(b)}`;
}

/** WCAG 2.1 Relative Luminance (0..1) */
export function relativeLuminance(r: number, g: number, b: number): number {
  const channel = (v: number) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
  };
  return 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
}

/**
 * Derive 3 semantic roles from a single brand/custom accent color:
 * 1. --accent (light airy ambient hue)
 * 2. --accent-fill + --accent-btn-text (solid button gradient + WCAG auto contrast ink)
 * 3. --accent-text (readable text/badge accent on light or dark surfaces)
 */
export function deriveAccentTokens(hex: string, isDark: boolean): DerivedAccentTokens {
  const baseRgb = hexToRgb(hex);
  const { h, s, l } = rgbToHsl(baseRgb.r, baseRgb.g, baseRgb.b);

  // 1. Ambient accent: avoid neon oversaturation
  const ambS = clamp(s, 22, 68);
  const ambL = isDark ? clamp(l, 58, 72) : clamp(l, 48, 66);
  const ambRgb = hslToRgb(h, ambS, ambL);
  const accent = rgbToHex(ambRgb.r, ambRgb.g, ambRgb.b);

  // 2. Primary button fill gradient (solid, balanced luminance)
  const fillS = clamp(s, 28, 72);
  const fillL1 = isDark ? clamp(l, 48, 64) : clamp(l, 42, 64);
  const fillL2 = clamp(fillL1 - 7, 30, 58);
  const fillRgb1 = hslToRgb(h, fillS, fillL1);
  const fillRgb2 = hslToRgb((h + 10) % 360, clamp(fillS + 4, 28, 76), fillL2);
  const fillHoverRgb1 = hslToRgb(h, clamp(fillS + 4, 30, 76), clamp(fillL1 + 3, 35, 68));
  const fillHoverRgb2 = hslToRgb((h + 10) % 360, clamp(fillS + 6, 30, 78), clamp(fillL2 + 2, 30, 62));

  const avgLum =
    (relativeLuminance(fillRgb1.r, fillRgb1.g, fillRgb1.b) +
      relativeLuminance(fillRgb2.r, fillRgb2.g, fillRgb2.b)) /
    2;
  const accentBtnText = avgLum > 0.42 ? "#1e1a24" : "#ffffff";

  // 3. Semantic text accent (high contrast against light mist or dark obsidian card)
  const textS = clamp(s, 30, 72);
  const textL = isDark ? clamp(l + 18, 68, 82) : clamp(l - 12, 28, 42);
  const textRgb = hslToRgb(h, textS, textL);
  const accentText = rgbToHex(textRgb.r, textRgb.g, textRgb.b);

  return {
    accent,
    accentSoft: `rgba(${ambRgb.r}, ${ambRgb.g}, ${ambRgb.b}, ${isDark ? 0.16 : 0.11})`,
    accentGlow: `rgba(${ambRgb.r}, ${ambRgb.g}, ${ambRgb.b}, ${isDark ? 0.24 : 0.18})`,
    accentRing: `rgba(${ambRgb.r}, ${ambRgb.g}, ${ambRgb.b}, ${isDark ? 0.36 : 0.28})`,
    accentFill: `linear-gradient(135deg, ${rgbToHex(fillRgb1.r, fillRgb1.g, fillRgb1.b)}, ${rgbToHex(fillRgb2.r, fillRgb2.g, fillRgb2.b)})`,
    accentFillHover: `linear-gradient(135deg, ${rgbToHex(fillHoverRgb1.r, fillHoverRgb1.g, fillHoverRgb1.b)}, ${rgbToHex(fillHoverRgb2.r, fillHoverRgb2.g, fillHoverRgb2.b)})`,
    accentBtnText,
    accentText,
  };
}
