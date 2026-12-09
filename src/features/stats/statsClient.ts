import { invoke } from "@tauri-apps/api/core";

export type Counts = { passed: number; failed: number };

export type UsageStats = {
    /** When the first job was recorded, in Unix milliseconds. */
    since: number | null;
    programmed: Counts;
    verified: Counts;
    read: Counts;
    tested: Counts;
    jobs: number;
    busyMillis: number;
};

const demoStats: UsageStats = {
    since: Date.UTC(2026, 9, 14),
    programmed: { passed: 128, failed: 3 },
    verified: { passed: 41, failed: 1 },
    read: { passed: 57, failed: 0 },
    tested: { passed: 36, failed: 4 },
    jobs: 312,
    busyMillis: 11_520_000,
};

export function loadUsageStats(demo: boolean) {
    return demo
        ? Promise.resolve(demoStats)
        : invoke<UsageStats>("usage_stats");
}
