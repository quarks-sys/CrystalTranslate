import { useEffect, useSyncExternalStore } from "react";
import { AppearanceConfig } from "./types";

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

function subscribe(onChange: () => void): () => void {
  systemDark.addEventListener("change", onChange);
  return () => systemDark.removeEventListener("change", onChange);
}

/** Applies light or dark to the page, follows Windows when asked to, and returns whether it is dark. */
export function useAppearance({ mode, darkMode }: AppearanceConfig): boolean {
  const systemIsDark = useSyncExternalStore(subscribe, () => systemDark.matches);
  // Configs from before `mode` existed only have `darkMode`
  const dark = mode === "system" ? systemIsDark : mode ? mode === "dark" : darkMode;

  useEffect(() => {
    document.documentElement.dataset.mode = dark ? "dark" : "light";
  }, [dark]);

  return dark;
}
