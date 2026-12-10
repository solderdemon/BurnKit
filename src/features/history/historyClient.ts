import { invoke } from "@tauri-apps/api/core";

export type HistoryOutcome = "passed" | "failed" | "error";

export type HistoryEntry = {
    startedUnixMs: number;
    durationMs: number;
    /** The job operation in its wire form, or `logicAutoFind`, `spiAutodetect`, `selfTest`, `sramTest`. */
    operation: string;
    chip: string;
    programmer: string | null;
    firmware: string | null;
    outcome: HistoryOutcome;
    /** What the job reported, in English. */
    detail: string;
};

const demoStart = Date.UTC(2026, 11, 9, 14, 20);

const demoEntries: HistoryEntry[] = [
    [
        "program",
        "SST39SF040",
        "passed",
        "Programmed and verified all 524288 bytes.",
        48_200,
    ],
    [
        "verify",
        "SST39SF040",
        "failed",
        "Mismatch at 0x1F00: expected AA, read FF",
        6_100,
    ],
    ["read", "W25Q64JV", "passed", "8388608 bytes, CRC-32 3A1C55E0", 21_400],
    ["logicTest", "74HC00", "failed", "2 of 8 vectors failed, pins 3, 6", 900],
    ["blankCheck", "AT28C256", "passed", "Blank", 2_300],
    [
        "sramTest",
        "AS6C62256-55PCN",
        "passed",
        "data bus, address bus, memory cells",
        3_800,
    ],
    [
        "readId",
        "SST39SF040",
        "error",
        "Reconnect the programmer and try again.",
        400,
    ],
].map(([operation, chip, outcome, detail, durationMs], index) => ({
    startedUnixMs: demoStart - index * 7_380_000,
    durationMs: durationMs as number,
    operation: operation as string,
    chip: chip as string,
    programmer: "T48",
    firmware: "00.1.39",
    outcome: outcome as HistoryOutcome,
    detail: detail as string,
}));

/** Every kept job, newest first. */
export function loadHistory(demo: boolean) {
    return demo
        ? Promise.resolve(demoEntries)
        : invoke<HistoryEntry[]>("operation_history");
}

/** Saves the history as CSV through the native save dialog. Returns false when cancelled. */
export function exportHistory(title: string, filter: string) {
    return invoke<boolean>("save_operation_history", { title, filter });
}
