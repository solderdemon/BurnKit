// The dismissal is kept in localStorage, like the language preference.
const storageKey = "burnkit.firstLaunchNoticeDismissed";

export const statusUrl = "https://github.com/solderdemon/BurnKit#status";

/** Whether the first-launch notice was dismissed on this machine. */
export function firstLaunchDismissed() {
    try {
        return localStorage.getItem(storageKey) === "1";
    } catch {
        return false;
    }
}

export function rememberFirstLaunchDismissed() {
    try {
        localStorage.setItem(storageKey, "1");
    } catch {
        /* Storage can be unavailable. */
    }
}
