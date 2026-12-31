import { AppearanceConfig, ThemeId } from "./types";
import { deriveAccentTokens, hexToRgb } from "./colorEngine";

export interface ThemePreset {
  id: ThemeId;
  name: string;
  subtitle: string;
  category: "neutral" | "healing";
  defaultDark: boolean;
  accentHex: string;
  light: {
    bg: string;
    bgSubtle: string;
    cardRgb: string;
    text: string;
    text2: string;
    text3: string;
    orbs: [string, string, string, string, string];
  };
  dark: {
    bg: string;
    bgSubtle: string;
    cardRgb: string;
    text: string;
    text2: string;
    text3: string;
    orbs: [string, string, string, string, string];
  };
}

export const THEME_PRESETS: ThemePreset[] = [
  {
    id: "ink-orient",
    name: "现代东方水墨",
    subtitle: "宣纸留白 · 远山青墨 · 极微朱砂",
    category: "neutral",
    defaultDark: false,
    accentHex: "#3f726c",
    light: {
      bg: "#f5f4ef",
      bgSubtle: "#eceae2",
      cardRgb: "255, 254, 250",
      text: "#1f2423",
      text2: "#505957",
      text3: "#7c8582",
      orbs: [
        "rgba(88, 140, 132, 0.24)",
        "rgba(156, 179, 172, 0.22)",
        "rgba(199, 136, 122, 0.14)",
        "rgba(120, 152, 168, 0.18)",
        "rgba(222, 212, 192, 0.26)",
      ],
    },
    dark: {
      bg: "#121616",
      bgSubtle: "#191f1f",
      cardRgb: "26, 33, 33",
      text: "#edf2f0",
      text2: "#adb9b6",
      text3: "#778683",
      orbs: [
        "rgba(64, 136, 126, 0.24)",
        "rgba(49, 92, 108, 0.22)",
        "rgba(168, 92, 82, 0.13)",
        "rgba(76, 118, 112, 0.18)",
        "rgba(38, 60, 68, 0.24)",
      ],
    },
  },
  {
    id: "film-mist",
    name: "电影胶片雾光",
    subtitle: "冷白极简 · 35mm 棱镜雾蓝",
    category: "neutral",
    defaultDark: false,
    accentHex: "#497294",
    light: {
      bg: "#f3f5f9",
      bgSubtle: "#e8ecf3",
      cardRgb: "252, 254, 255",
      text: "#1c222d",
      text2: "#4d586b",
      text3: "#7d889c",
      orbs: [
        "rgba(96, 146, 192, 0.24)",
        "rgba(148, 176, 206, 0.22)",
        "rgba(182, 162, 198, 0.16)",
        "rgba(122, 182, 194, 0.18)",
        "rgba(208, 222, 238, 0.28)",
      ],
    },
    dark: {
      bg: "#11151d",
      bgSubtle: "#181e29",
      cardRgb: "24, 31, 44",
      text: "#edf1f7",
      text2: "#aab6c9",
      text3: "#748199",
      orbs: [
        "rgba(72, 128, 184, 0.25)",
        "rgba(94, 110, 172, 0.20)",
        "rgba(54, 140, 158, 0.18)",
        "rgba(126, 98, 156, 0.15)",
        "rgba(42, 72, 108, 0.24)",
      ],
    },
  },
  {
    id: "paris-dawn",
    name: "日系粉墨晕染",
    subtitle: "Parisian Dawn · 低饱和胶片微光",
    category: "neutral",
    defaultDark: false,
    accentHex: "#9b6b7d",
    light: {
      bg: "#f7f3f3",
      bgSubtle: "#eee7e8",
      cardRgb: "255, 252, 252",
      text: "#291f24",
      text2: "#605158",
      text3: "#8f7f86",
      orbs: [
        "rgba(196, 146, 164, 0.24)",
        "rgba(164, 158, 196, 0.20)",
        "rgba(222, 178, 158, 0.20)",
        "rgba(148, 176, 186, 0.16)",
        "rgba(232, 208, 214, 0.26)",
      ],
    },
    dark: {
      bg: "#171317",
      bgSubtle: "#201a20",
      cardRgb: "35, 28, 35",
      text: "#f4edf0",
      text2: "#beaeb5",
      text3: "#897880",
      orbs: [
        "rgba(176, 104, 130, 0.24)",
        "rgba(120, 104, 162, 0.20)",
        "rgba(182, 128, 106, 0.16)",
        "rgba(88, 124, 142, 0.16)",
        "rgba(96, 58, 76, 0.22)",
      ],
    },
  },
  {
    id: "storybook-ink",
    name: "绘本异想墨线",
    subtitle: "暖象牙水彩纸 · 细钢笔蓝墨",
    category: "neutral",
    defaultDark: false,
    accentHex: "#4f6d82",
    light: {
      bg: "#f8f4eb",
      bgSubtle: "#efe9db",
      cardRgb: "255, 253, 247",
      text: "#26231e",
      text2: "#5c564c",
      text3: "#8a8376",
      orbs: [
        "rgba(118, 154, 180, 0.22)",
        "rgba(218, 186, 132, 0.22)",
        "rgba(166, 184, 148, 0.18)",
        "rgba(206, 156, 140, 0.15)",
        "rgba(232, 220, 194, 0.28)",
      ],
    },
    dark: {
      bg: "#171512",
      bgSubtle: "#211e19",
      cardRgb: "35, 32, 27",
      text: "#f3efe6",
      text2: "#beb6a8",
      text3: "#898174",
      orbs: [
        "rgba(84, 126, 156, 0.24)",
        "rgba(164, 130, 78, 0.18)",
        "rgba(104, 134, 96, 0.16)",
        "rgba(150, 98, 84, 0.14)",
        "rgba(72, 62, 48, 0.24)",
      ],
    },
  },
  {
    id: "mist-lavender",
    name: "微雾薰衣草",
    subtitle: "通透浅紫雾 · 宁静专注氛围",
    category: "healing",
    defaultDark: false,
    accentHex: "#7768b0",
    light: {
      bg: "#f5f4fa",
      bgSubtle: "#ebe9f5",
      cardRgb: "253, 252, 255",
      text: "#211d2e",
      text2: "#554e6b",
      text3: "#847d9c",
      orbs: [
        "rgba(146, 132, 212, 0.24)",
        "rgba(184, 156, 220, 0.20)",
        "rgba(130, 174, 216, 0.18)",
        "rgba(204, 162, 194, 0.16)",
        "rgba(216, 212, 240, 0.26)",
      ],
    },
    dark: {
      bg: "#13121c",
      bgSubtle: "#1b1928",
      cardRgb: "29, 26, 43",
      text: "#f0eef8",
      text2: "#b5aecb",
      text3: "#7e7796",
      orbs: [
        "rgba(122, 104, 198, 0.26)",
        "rgba(154, 112, 186, 0.20)",
        "rgba(84, 134, 188, 0.18)",
        "rgba(164, 104, 146, 0.15)",
        "rgba(66, 56, 110, 0.24)",
      ],
    },
  },
  {
    id: "sakura-soft",
    name: "樱花柔和",
    subtitle: "浅暖微粉底 · 轻盈花瓣柔光",
    category: "healing",
    defaultDark: false,
    accentHex: "#d47f96",
    light: {
      bg: "#faf5f6",
      bgSubtle: "#f3e9ec",
      cardRgb: "255, 252, 253",
      text: "#2b1f24",
      text2: "#634f57",
      text3: "#947e87",
      orbs: [
        "rgba(236, 166, 186, 0.26)",
        "rgba(244, 194, 182, 0.22)",
        "rgba(196, 168, 218, 0.18)",
        "rgba(242, 206, 216, 0.26)",
        "rgba(176, 196, 218, 0.15)",
      ],
    },
    dark: {
      bg: "#181216",
      bgSubtle: "#221a1f",
      cardRgb: "37, 28, 34",
      text: "#f7edf1",
      text2: "#c4aeb7",
      text3: "#8f7882",
      orbs: [
        "rgba(206, 116, 146, 0.25)",
        "rgba(182, 120, 112, 0.18)",
        "rgba(136, 102, 168, 0.18)",
        "rgba(146, 78, 104, 0.20)",
        "rgba(78, 52, 68, 0.22)",
      ],
    },
  },
  {
    id: "obsidian-care",
    name: "深色护眼",
    subtitle: "深梅黑曜石 · 低蓝光雾蓝高光",
    category: "healing",
    defaultDark: true,
    accentHex: "#7f9ad4",
    light: {
      bg: "#f2f3f7",
      bgSubtle: "#e6e8f0",
      cardRgb: "252, 253, 255",
      text: "#1d202b",
      text2: "#50566b",
      text3: "#80879e",
      orbs: [
        "rgba(128, 154, 212, 0.24)",
        "rgba(154, 144, 204, 0.20)",
        "rgba(116, 174, 192, 0.18)",
        "rgba(182, 172, 214, 0.18)",
        "rgba(208, 216, 236, 0.26)",
      ],
    },
    dark: {
      bg: "#111118",
      bgSubtle: "#181822",
      cardRgb: "26, 26, 38",
      text: "#eef0f8",
      text2: "#adb2c8",
      text3: "#767c94",
      orbs: [
        "rgba(104, 134, 204, 0.26)",
        "rgba(132, 108, 186, 0.22)",
        "rgba(72, 142, 166, 0.18)",
        "rgba(114, 92, 152, 0.16)",
        "rgba(54, 64, 104, 0.25)",
      ],
    },
  },
];

export function getThemePreset(id: ThemeId): ThemePreset {
  return THEME_PRESETS.find((t) => t.id === id) ?? THEME_PRESETS[0];
}

export function applyAppearanceToDocument(appearance: AppearanceConfig): void {
  const root = document.documentElement;
  const preset = getThemePreset(appearance.themeId);
  const isDark = appearance.darkMode;
  const palette = isDark ? preset.dark : preset.light;
  const accentHex = appearance.customAccentHex || preset.accentHex;
  const derived = deriveAccentTokens(accentHex, isDark);

  root.dataset.theme = appearance.themeId;
  root.dataset.mode = isDark ? "dark" : "light";
  root.dataset.glass = appearance.glassEnabled ? "on" : "off";
  root.dataset.glassScope = appearance.glassScope;
  root.dataset.radius = appearance.radiusMode;
  root.dataset.motion = appearance.motionEnabled ? "on" : "off";

  root.style.setProperty("--bg", palette.bg);
  root.style.setProperty("--bg-subtle", palette.bgSubtle);
  root.style.setProperty("--card-rgb", palette.cardRgb);
  root.style.setProperty("--text", palette.text);
  root.style.setProperty("--text2", palette.text2);
  root.style.setProperty("--text3", palette.text3);

  // Glass optical controls (Crystal UI Spec 2.1 & 2.2)
  const opacity = Math.min(0.82, Math.max(0.14, appearance.glassOpacity));
  const blur = Math.min(32, Math.max(8, appearance.glassBlur));
  root.style.setProperty("--glass-opacity", opacity.toFixed(2));
  root.style.setProperty("--glass-blur", `${blur}px`);
  root.style.setProperty(
    "--card",
    appearance.glassEnabled
      ? `rgba(${palette.cardRgb}, ${opacity.toFixed(2)})`
      : `rgba(${palette.cardRgb}, ${isDark ? "0.94" : "0.96"})`
  );
  root.style.setProperty(
    "--card-solid",
    `rgba(${palette.cardRgb}, ${isDark ? "0.92" : "0.94"})`
  );
  root.style.setProperty(
    "--popover-bg",
    `rgba(${palette.cardRgb}, ${isDark ? "0.94" : "0.95"})`
  );

  // Anti-"dead white frame" border rule (Crystal UI Spec 2.2)
  root.style.setProperty(
    "--line",
    isDark ? "rgba(255, 255, 255, 0.13)" : "rgba(44, 30, 48, 0.075)"
  );
  root.style.setProperty(
    "--line-subtle",
    isDark ? "rgba(255, 255, 255, 0.07)" : "rgba(44, 30, 48, 0.05)"
  );
  root.style.setProperty(
    "--glass-inset",
    isDark
      ? "inset 0 1px 0 rgba(255, 255, 255, 0.22)"
      : "inset 0 1px 0 rgba(255, 255, 255, 0.28)"
  );
  root.style.setProperty(
    "--shadow-card",
    isDark
      ? "0 8px 28px rgba(0, 0, 0, 0.34), 0 1px 2px rgba(0, 0, 0, 0.26)"
      : "0 6px 24px rgba(32, 26, 40, 0.055), 0 1px 2px rgba(32, 26, 40, 0.04)"
  );
  root.style.setProperty(
    "--shadow-popover",
    isDark
      ? "0 18px 46px rgba(0, 0, 0, 0.56), 0 2px 8px rgba(0, 0, 0, 0.35)"
      : "0 16px 42px rgba(32, 26, 40, 0.13), 0 2px 8px rgba(32, 26, 40, 0.06)"
  );

  // 3-Role Accent Tokens
  root.style.setProperty("--accent", derived.accent);
  root.style.setProperty("--accent-soft", derived.accentSoft);
  root.style.setProperty("--accent-glow", derived.accentGlow);
  root.style.setProperty("--accent-ring", derived.accentRing);
  root.style.setProperty("--accent-fill", derived.accentFill);
  root.style.setProperty("--accent-fill-hover", derived.accentFillHover);
  root.style.setProperty("--accent-btn-text", derived.accentBtnText);
  root.style.setProperty("--accent-text", derived.accentText);

  // 5-Orb Ambient Canvas (tinted with custom accent when custom color is set)
  if (appearance.customAccentHex) {
    const rgb = hexToRgb(appearance.customAccentHex);
    root.style.setProperty("--orb-1", `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${isDark ? 0.28 : 0.24})`);
    root.style.setProperty("--orb-2", palette.orbs[1]);
    root.style.setProperty("--orb-3", `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, ${isDark ? 0.18 : 0.16})`);
    root.style.setProperty("--orb-4", palette.orbs[3]);
    root.style.setProperty("--orb-5", palette.orbs[4]);
  } else {
    palette.orbs.forEach((orb, idx) => {
      root.style.setProperty(`--orb-${idx + 1}`, orb);
    });
  }

  // Banner feather
  root.style.setProperty("--banner-feather", `${appearance.bannerFeather}%`);
}

export const DEFAULT_APPEARANCE: AppearanceConfig = {
  themeId: "ink-orient",
  darkMode: false,
  customAccentHex: null,
  glassEnabled: true,
  glassScope: "all",
  glassOpacity: 0.34,
  glassBlur: 18,
  radiusMode: "refined",
  motionEnabled: true,
  sidebarCollapsed: false,
  bannerFeather: 46,
  customWallpaper: null,
  customBanner: null,
};
