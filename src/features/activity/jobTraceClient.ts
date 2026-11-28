import { invoke } from "@tauri-apps/api/core";

/** Save the last job's USB trace through the native save dialog. Returns false when cancelled. */
export function saveJobTrace(title: string, filter: string) {
    return invoke<boolean>("save_job_trace", { title, filter });
}
