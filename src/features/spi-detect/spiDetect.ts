import { invoke } from "@tauri-apps/api/core";
import type {
    JobProgress,
    JobResult,
    SpiDetectOptions,
    SpiDetectReport,
    SpiDetectRequest,
} from "../../shared/contracts";
import { runJob } from "../chip-jobs/chipJobs";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** The ID as three hex bytes: manufacturer, memory type, capacity. */
export function jedecHex(id: number) {
    return id.toString(16).toUpperCase().padStart(6, "0");
}

/** The activity line for a finished autodetect. */
export function spiDetectSummary(report: SpiDetectReport, t: Translate) {
    if (!report.responded)
        return t("spiDetect.noResponse", { id: jedecHex(report.jedecId) });
    return t(
        report.matches.length
            ? "spiDetect.matchesSummary"
            : "spiDetect.noMatchSummary",
        {
            id: jedecHex(report.jedecId),
            names: report.matches.map(({ name }) => name).join(", "),
        },
    );
}

// DIP-8 in the T48 socket: pins 1-4 at the top left, 5-8 at the top right.
const demoOptions: SpiDetectOptions = {
    reason: null,
    pinCounts: [8, 16],
    placement: {
        socketPins: 40,
        chipPinToSocket: [1, 2, 3, 4, 37, 38, 39, 40],
    },
};

export async function loadSpiDetectOptions(demo: boolean) {
    return demo ? demoOptions : invoke<SpiDetectOptions>("spi_detect_options");
}

export async function runSpiDetect(
    demo: boolean,
    request: SpiDetectRequest,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    if (!demo) return runJob("start_spi_detect", { request }, onProgress);
    onProgress({
        jobId: "demo-spi-detect",
        phase: "chipId",
        bytesDone: null,
        bytesTotal: null,
    });
    await new Promise((resolve) => window.setTimeout(resolve, 300));
    // The demo socket holds a W25Q64 in DIP-8; nothing answers at 16 pins.
    const found = request.pins === 8;
    return {
        kind: "spiDetect",
        pins: request.pins,
        jedecId: found ? 0xef4017 : 0xffffff,
        responded: found,
        matches: found
            ? ["W25Q64BV", "W25Q64FV", "W25Q64JV"].map((name) => ({
                  name,
                  manufacturer: "Winbond",
              }))
            : [],
    };
}
