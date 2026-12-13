// The answer is kept in localStorage, like the language preference.
const storageKey = "burnkit.updateChecks";

/** Whether BurnKit checks for updates at launch; null until the user answers. */
export function updateChecksEnabled(): boolean | null {
    try {
        const saved = localStorage.getItem(storageKey);
        return saved === "on" ? true : saved === "off" ? false : null;
    } catch {
        return null;
    }
}

export function setUpdateChecksEnabled(enabled: boolean) {
    try {
        localStorage.setItem(storageKey, enabled ? "on" : "off");
    } catch {
        /* Storage can be unavailable. */
    }
}
