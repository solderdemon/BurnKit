import { useSyncExternalStore } from "react";
import { type AvailableUpdate, findUpdate } from "./updateClient";
import {
    setUpdateChecksEnabled,
    updateChecksEnabled,
} from "./updatePreference";

export type UpdateState = {
    /** Whether BurnKit checks at launch; null until the user answers. */
    checksEnabled: boolean | null;
    status: "idle" | "checking" | "current" | "available" | "failed";
    update: AvailableUpdate | null;
    error: string | null;
    /** Whether the update prompt is on screen. */
    promptOpen: boolean;
};

let state: UpdateState = {
    checksEnabled: updateChecksEnabled(),
    status: "idle",
    update: null,
    error: null,
    promptOpen: false,
};
const listeners = new Set<() => void>();

function setState(next: Partial<UpdateState>) {
    state = { ...state, ...next };
    for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
    listeners.add(listener);
    return () => listeners.delete(listener);
}

/** One update check for the whole app, shared by the prompt and Settings. */
export function useUpdateState() {
    return useSyncExternalStore(subscribe, () => state);
}

/**
 * Asks the release server for a newer version. A background check stays
 * quiet when it fails; one the user started reports the error.
 */
export async function checkForUpdates(demo: boolean, manual: boolean) {
    if (state.status === "checking") return;
    setState({ status: "checking", error: null });
    try {
        const update = await findUpdate(demo);
        setState(
            update
                ? { status: "available", update, promptOpen: true }
                : { status: "current", update: null },
        );
    } catch (error) {
        console.error("Could not check for updates", error);
        setState(
            manual
                ? { status: "failed", error: String(error) }
                : { status: "idle" },
        );
    }
}

/** Demo mode answers for this session only. */
export function setChecksEnabled(enabled: boolean, demo: boolean) {
    if (!demo) setUpdateChecksEnabled(enabled);
    setState({ checksEnabled: enabled });
}

export function openUpdatePrompt() {
    if (state.update) setState({ promptOpen: true });
}

export function closeUpdatePrompt() {
    setState({ promptOpen: false });
}
