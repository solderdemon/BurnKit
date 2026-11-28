import type {
    BufferMetadata,
    JobProgress,
    JobResult,
    UnstableReport,
} from "../../shared/contracts";
import { hex } from "../../shared/format";

export const defaultPasses = 2;
export const passChoices = [2, 3, 4, 5];

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** The activity line for a stable read whose passes disagreed. */
export function unstableSummary(report: UnstableReport, t: Translate) {
    const addresses = report.runs
        .map(({ start, length }) =>
            length > 1
                ? t("operations.unstableRun", {
                      address: hex(start, 8),
                      count: length.toLocaleString(),
                  })
                : hex(start, 8),
        )
        .join(", ");
    const hidden = report.runCount - report.runs.length;
    return t("operations.unstableRead", {
        passes: report.differingPasses.join(", "),
        total: report.passes,
        bytes: t("operations.unstableBytes", {
            count: report.differingBytes,
            value: report.differingBytes.toLocaleString(),
        }),
        runs: t("operations.unstableRuns", {
            count: report.runCount,
            value: report.runCount.toLocaleString(),
        }),
        addresses,
        more:
            hidden > 0
                ? t("operations.unstableMoreRuns", {
                      count: hidden.toLocaleString(),
                  })
                : "",
    });
}

function delay(ms: number) {
    return new Promise<void>((resolve) => window.setTimeout(resolve, ms));
}

/**
 * A demo stable read. "unstable" makes pass 2 disagree, "disconnect" stops
 * the job halfway through pass 2, and anything else is a stable read.
 */
export async function simulateStableRead(
    passes: number,
    scenario: string,
    dump: BufferMetadata,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    const jobId = "demo";
    const total = dump.size;
    for (let pass = 1; pass <= passes; pass++) {
        for (const share of [0, 0.5, 1]) {
            if (scenario === "disconnect" && pass === 2 && share === 1) {
                return {
                    kind: "operationError",
                    message: "Programmer disconnected during transfer.",
                    targetMayHaveChanged: false,
                    requiresReconnect: true,
                    checkPlacement: false,
                };
            }
            onProgress({
                jobId,
                phase: "transfer",
                bytesDone: total * share,
                bytesTotal: total,
                pass,
                passCount: passes,
            });
            await delay(160);
        }
    }
    onProgress({ jobId, phase: "cleanup", bytesDone: null, bytesTotal: null });
    await delay(120);
    if (scenario === "unstable") {
        return {
            kind: "unstableRead",
            passes,
            differingPasses: [2],
            differingBytes: 7,
            runCount: 3,
            runs: [
                { start: 0x1f40, length: 4 },
                { start: 0x3a000, length: 2 },
                { start: total - 1, length: 1 },
            ],
            lastAddress: total - 1,
        };
    }
    return {
        kind: "readComplete",
        buffer: { ...dump, stablePasses: passes },
    };
}
