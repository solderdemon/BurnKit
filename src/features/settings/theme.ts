import { setTheme } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";

type ThemePreference = "system" | "light" | "dark";

const storageKey = "burnkit.theme";
const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");
let preference = readPreference();

function readPreference(): ThemePreference {
    try {
        const saved = localStorage.getItem(storageKey);
        if (saved === "light" || saved === "dark") return saved;
    } catch {
        /* Storage can be unavailable. */
    }
    return "system";
}

function applyPalette() {
    const system = systemTheme.matches ? "dark" : "light";
    document.documentElement.dataset.theme =
        preference === "system" ? system : preference;
}

function applyTheme() {
    applyPalette();
    if (isTauri()) {
        void setTheme(preference === "system" ? null : preference).catch(
            (error) =>
                console.error("Could not update the native theme", error),
        );
    }
}

export function initializeTheme() {
    systemTheme.addEventListener("change", applyPalette);
    applyTheme();
}

export function getThemePreference() {
    return preference;
}

export function setThemePreference(value: ThemePreference) {
    preference = value;
    applyTheme();
    try {
        localStorage.setItem(storageKey, value);
    } catch {
        /* Storage can be unavailable. */
    }
}
