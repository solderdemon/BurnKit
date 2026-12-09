import { useState } from "react";

// Favorites are keyed like picker rows: catalog names, and app-handled
// entries with a "pinned:" prefix, since the two can share a name.
const storageKey = "burnkit.favoriteChips";

const pinnedPrefix = "pinned:";

export const pinnedKey = (name: string) => `${pinnedPrefix}${name}`;

/** The favorites the programmer catalog holds. */
export const catalogFavorites = (favorites: string[]) =>
    favorites.filter((key) => !key.startsWith(pinnedPrefix));

function readFavorites(): string[] {
    try {
        const saved = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
        return Array.isArray(saved)
            ? saved.filter((key) => typeof key === "string")
            : [];
    } catch {
        return [];
    }
}

export function useFavoriteChips() {
    const [favorites, setFavorites] = useState(readFavorites);

    function toggleFavorite(key: string) {
        const next = favorites.includes(key)
            ? favorites.filter((favorite) => favorite !== key)
            : [...favorites, key];
        setFavorites(next);
        try {
            localStorage.setItem(storageKey, JSON.stringify(next));
        } catch {
            /* Storage can be unavailable. */
        }
    }

    return { favorites, toggleFavorite };
}
