import { Channel, invoke } from "@tauri-apps/api/core";
import type {
    JobProgress,
    JobRejection,
    JobRequest,
    JobResult,
    JobStatus,
    ReadOperation,
} from "./contracts";

export const demoBlankCrc32 = "504BF849";

export const readOperationLabels: Record<ReadOperation, string> = {
    read: "Read",
    readId: "Read ID",
    blankCheck: "Blank Check",
};

export type DemoResponse =
    | "normal"
    | "blank"
    | "wrongId"
    | "badContact"
    | "disconnect";

function delay(ms: number) {
    return new Promise<void>((resolve) => window.setTimeout(resolve, ms));
}

export async function runChipJob(
    operation: ReadOperation,
    chipName: string,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    const request: JobRequest = {
        operation,
        chipName,
        connection: "zif",
        region: "code",
        image: null,
    };
    const events = new Channel<JobProgress>();
    events.onmessage = onProgress;
    try {
        const id = await invoke<string>("start_job", {
            request,
            onProgress: events,
        });
        for (;;) {
            const status = await invoke<JobStatus>("job_status", { id });
            if (status.state === "finished") return status.result;
            await delay(120);
        }
    } finally {
        events.onmessage = () => {};
    }
}

export function chipJobError(reason: unknown) {
    if (typeof reason === "object" && reason !== null && "reason" in reason) {
        const rejection = reason as JobRejection;
        return rejection.reason === "busy"
            ? "The programmer is busy."
            : rejection.message;
    }
    return String(reason);
}

export async function simulateChipJob(
    operation: ReadOperation,
    scenario: DemoResponse,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    const jobId = "demo";
    const total = operation === "read" ? 524288 : null;
    await delay(170);
    if (scenario === "badContact") {
        return { kind: "pinContact", badPins: [1, 2, 31, 32] };
    }
    if (scenario === "disconnect") {
        return {
            kind: "operationError",
            message: "Programmer disconnected during transfer.",
            targetMayHaveChanged: false,
            requiresReconnect: true,
            checkPlacement: false,
        };
    }
    if (operation === "readId" || scenario === "wrongId") {
        return {
            kind: "chipId",
            expected: 0xbfb7,
            observed: scenario === "wrongId" ? 0xbfb6 : 0xbfb7,
            matches: scenario !== "wrongId",
        };
    }
    onProgress({
        jobId,
        phase: "transfer",
        bytesDone: total === null ? null : total / 2,
        bytesTotal: total,
    });
    await delay(240);
    onProgress({ jobId, phase: "cleanup", bytesDone: null, bytesTotal: null });
    await delay(120);
    if (operation === "blankCheck") {
        return {
            kind: "blankCheck",
            blankValue: 0xff,
            firstNonBlankAddress: scenario === "blank" ? null : 1,
        };
    }
    return {
        kind: "readComplete",
        buffer: {
            id: "dump",
            revision: Date.now(),
            source: "SST39SF040 dump",
            size: 524288,
            crc32: scenario === "blank" ? demoBlankCrc32 : "F26E5571",
            chipName: "SST39SF040",
            region: "code",
        },
    };
}
