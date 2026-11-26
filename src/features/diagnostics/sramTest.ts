import { Channel, invoke } from "@tauri-apps/api/core";
import type { DemoResponse } from "../chip-jobs/chipJobs";
import type profiles from "./sramProfiles.json";

export type SramProfile = (typeof profiles)[number];

export const sramTests = {
    dataBus: { label: "Data bus", scope: "Quick" },
    addressBus: { label: "Address bus", scope: "Quick" },
    memoryCells: { label: "Memory cells", scope: "Full scan · slower" },
    patternScan: { label: "Pattern scan", scope: "Seven passes · slower" },
} as const;

export type SramTest = keyof typeof sramTests;
export const sramTestOrder: SramTest[] = [
    "dataBus",
    "addressBus",
    "memoryCells",
    "patternScan",
];

export function hasFirmwareCellTest(
    profile: SramProfile,
    firmware: string | undefined,
) {
    return (
        !!profile.cellTestFirmware &&
        (firmware === profile.cellTestFirmware || firmware === "demo")
    );
}

type TestFailure =
    | { kind: "memoryCell"; address: number }
    | {
          kind: "mismatch";
          pattern: string | null;
          mismatch: { address: number; expected: number; actual: number };
      };

export interface SramReport {
    firmware: string;
    tests: Array<{
        test: SramTest;
        failures: TestFailure[];
    }>;
}

export class SramTestError extends Error {
    constructor(
        message: string,
        readonly requiresReconnect: boolean,
    ) {
        super(message);
    }
}

export async function runSramTest(
    profile: SramProfile,
    tests: SramTest[],
    progress: (percent: number | null) => void,
    demoScenario?: DemoResponse,
): Promise<SramReport> {
    if (demoScenario === undefined) {
        const onProgress = new Channel<{ done: number; total: number }>();
        onProgress.onmessage = ({ done, total }) =>
            progress(total ? Math.floor((done / total) * 100) : null);
        try {
            return await invoke("test_sram", {
                part: profile.part,
                tests,
                onProgress,
            });
        } catch (reason) {
            if (
                typeof reason === "object" &&
                reason !== null &&
                "message" in reason &&
                typeof reason.message === "string"
            ) {
                throw new SramTestError(
                    reason.message,
                    "requiresReconnect" in reason &&
                        reason.requiresReconnect === true,
                );
            }
            throw reason;
        }
    }

    const results: SramReport["tests"] = [];
    for (const test of tests) {
        const useFirmware =
            test === "memoryCells" && hasFirmwareCellTest(profile, "demo");
        if (useFirmware) progress(null);
        const slow = test === "memoryCells" || test === "patternScan";
        await new Promise((resolve) =>
            window.setTimeout(resolve, slow ? 800 : 180),
        );
        if (demoScenario === "disconnect") {
            throw new Error("Programmer disconnected during the SRAM test.");
        }
        const failures: TestFailure[] = [];
        if (demoScenario === "mismatch" && !results.length) {
            const address = test === "dataBus" ? 0 : profile.bytes - 1;
            failures.push(
                useFirmware
                    ? { kind: "memoryCell", address }
                    : {
                          kind: "mismatch",
                          pattern: slow ? "0xff" : null,
                          mismatch: { address, expected: 0xff, actual: 0xfb },
                      },
            );
        }
        results.push({ test, failures });
        progress(Math.floor((results.length / tests.length) * 100));
    }
    return { firmware: "demo", tests: results };
}
