// Recent chips are keyed like favorites: catalog names, and "pinned:"
// entries for the ones the app handles itself. Most recent first.
const storageKey = "burnkit.recentChips";

export const recentLimit = 8;

export function readRecentChips(): string[] {
    try {
        const saved = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
        return Array.isArray(saved)
            ? saved
                  .filter((key) => typeof key === "string")
                  .slice(0, recentLimit)
            : [];
    } catch {
        return [];
    }
}

/** Moves `key` to the front of the recent chips. */
export function rememberRecentChip(key: string) {
    const next = [
        key,
        ...readRecentChips().filter((recent) => recent !== key),
    ].slice(0, recentLimit);
    try {
        localStorage.setItem(storageKey, JSON.stringify(next));
    } catch {
        /* Storage can be unavailable. */
    }
}
