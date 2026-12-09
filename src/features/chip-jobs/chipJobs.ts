import { Channel, invoke } from "@tauri-apps/api/core";
import type {
    BufferMetadata,
    ChipDetail,
    JobOperation,
    JobProgress,
    JobRejection,
    JobRequest,
    JobResult,
    JobStatus,
    MemoryRegion,
} from "../../shared/contracts";

import { demoBlankCrc32 } from "../buffers/bufferClient";
import { demoLogicReport } from "../logic-test/logicTest";
import { simulateConfig } from "../mcu-config/mcuConfig";
import { demoContactReport } from "./contactCheck";
import { simulateStableRead } from "./stableRead";

export const operationLabels: Record<JobOperation, string> = {
    read: "Read",
    readId: "Read ID",
    blankCheck: "Blank Check",
    verify: "Verify",
    program: "Program",
    erase: "Erase",
    checkContacts: "Check Contacts",
    logicTest: "Logic Test",
    readConfig: "Read Config",
    writeConfig: "Write Config",
};

export type DemoResponse =
    | "normal"
    | "blank"
    | "wrongId"
    | "badContact"
    | "emptySocket"
    | "disconnect"
    | "mismatch"
    | "unstable"
    | "logicFail"
    | "selfTestFail";

function delay(ms: number) {
    return new Promise<void>((resolve) => window.setTimeout(resolve, ms));
}

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** The bytes the chip holds in the code or data region. */
export function regionBytes(chip: ChipDetail, region: MemoryRegion) {
    return region === "data"
        ? (chip.dataMemoryBytes ?? 0)
        : chip.codeMemoryBytes;
}

/** Why the buffer cannot be programmed or verified into `region`, or null. */
export function bufferCompatibility(
    buffer: BufferMetadata,
    chip: ChipDetail,
    t: Translate,
    region: MemoryRegion = "code",
) {
    if (chip.fuseCount !== null) {
        if (buffer.region !== "fuses") return t("operations.jedecRequired");
        const compatibleImage =
            buffer.id === "image" &&
            (buffer.size === chip.omittedSignature?.fullFuseCount ||
                buffer.size === chip.standardFuseCount);
        if (buffer.size !== chip.fuseCount && !compatibleImage)
            return t(
                "This JEDEC file contains {{count}} fuses; {{chip}} requires {{required}}.",
                {
                    count: buffer.size.toLocaleString(),
                    chip: chip.name,
                    required: chip.fuseCount.toLocaleString(),
                },
            );
        if (buffer.chipName && buffer.chipName !== chip.name)
            return t("operations.thisDumpBelongsTo", {
                chip: buffer.chipName,
            });
        return null;
    }
    if (buffer.region !== region) {
        if (buffer.region === "fuses") return t("operations.binRequired");
        return t(
            region === "data"
                ? "operations.eepromImageRequired"
                : "operations.codeImageRequired",
        );
    }
    if (buffer.size === 0) return t("operations.theImageIsEmpty");
    const capacity = regionBytes(chip, region);
    if (buffer.size > capacity) {
        return t(
            "This image has {{count}} bytes. {{chip}} holds {{capacity}} bytes.",
            {
                count: buffer.size.toLocaleString(),
                chip: chip.name,
                capacity: capacity.toLocaleString(),
            },
        );
    }
    if (buffer.chipName && buffer.chipName !== chip.name) {
        return t("operations.thisDumpBelongsTo", { chip: buffer.chipName });
    }
    return null;
}

export function bufferPadding(
    buffer: BufferMetadata,
    chip: ChipDetail,
    t: Translate,
) {
    if (buffer.region === "fuses") {
        const signature = chip.omittedSignature;
        if (buffer.id === "image" && buffer.size === signature?.fullFuseCount) {
            return t(
                "This profile clears the signature. Select {{profile}} to preserve and verify it.",
                { profile: signature.profile },
            );
        }
        return null;
    }
    const capacity = regionBytes(chip, buffer.region);
    if (chip.fuseCount !== null || buffer.size >= capacity) {
        return null;
    }
    return t("operations.theRemainingBytesWillBe", {
        count: (capacity - buffer.size).toLocaleString(),
    });
}

export async function runChipJob(
    request: JobRequest,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    return runJob("start_job", { request }, onProgress);
}

/**
 * Starts a job with `command` and polls it until it finishes. `onStarted`
 * receives the job ID, for cancelling it.
 */
export async function runJob(
    command: string,
    args: Record<string, unknown>,
    onProgress: (progress: JobProgress) => void,
    onStarted?: (id: string) => void,
): Promise<JobResult> {
    const events = new Channel<JobProgress>();
    events.onmessage = onProgress;
    try {
        const id = await invoke<string>(command, {
            ...args,
            onProgress: events,
        });
        onStarted?.(id);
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
    request: JobRequest,
    scenario: DemoResponse,
    onProgress: (progress: JobProgress) => void,
): Promise<JobResult> {
    const { operation, image } = request;
    const jobId = "demo";
    const total = request.region === "data" ? 1024 : 524288;
    const destructive = operation === "program" || operation === "erase";
    onProgress({
        jobId,
        phase: "preflight",
        bytesDone: null,
        bytesTotal: null,
    });
    await delay(170);
    if (operation === "logicTest") {
        onProgress({
            jobId,
            phase: "transfer",
            bytesDone: null,
            bytesTotal: null,
        });
        await delay(320);
        if (scenario === "disconnect")
            return {
                kind: "operationError",
                message: "Programmer disconnected during transfer.",
                targetMayHaveChanged: false,
                requiresReconnect: true,
                checkPlacement: false,
            };
        return { kind: "logicTest", ...demoLogicReport(scenario) };
    }
    // Other operations have no options and run every step.
    const steps = request.program;
    const step = async (phase: JobProgress["phase"]) => {
        onProgress({ jobId, phase, bytesDone: null, bytesTotal: null });
        await delay(170);
    };
    const contacts = demoContactReport(scenario);
    if (steps?.checkContacts) await step("contacts");
    if (
        operation === "checkContacts" ||
        (contacts.outcome !== "contact" && steps?.checkContacts !== false)
    ) {
        return { kind: "pinContact", ...contacts };
    }
    if (steps?.checkId) await step("chipId");
    if (
        (operation === "readId" && scenario !== "disconnect") ||
        (scenario === "wrongId" && steps?.checkId !== false)
    ) {
        return {
            kind: "chipId",
            expected: 0xbfb7,
            observed: scenario === "wrongId" ? 0xbfb6 : 0xbfb7,
            matches: scenario !== "wrongId",
        };
    }
    if (operation === "readConfig" || operation === "writeConfig") {
        await step("transfer");
        if (operation === "writeConfig") await step("verification");
        await step("cleanup");
        return {
            kind: "configuration",
            ...simulateConfig(request, scenario === "mismatch"),
        };
    }
    if (request.passes) {
        return simulateStableRead(
            request.passes,
            scenario,
            demoDump(scenario, request),
            onProgress,
        );
    }
    if (destructive && steps?.erase !== false) await step("erase");
    if (steps?.blankCheck) {
        await step("verification");
        if (!steps.erase && scenario !== "blank")
            return {
                kind: "operationError",
                message: "Chip is not blank at 0x00000001",
                targetMayHaveChanged: false,
                requiresReconnect: false,
                checkPlacement: false,
            };
    }
    if (operation !== "erase" && operation !== "verify") {
        onProgress({
            jobId,
            phase: "transfer",
            bytesDone: operation === "blankCheck" ? null : total / 2,
            bytesTotal: operation === "blankCheck" ? null : total,
        });
        await delay(240);
    }
    if (scenario === "disconnect") {
        return {
            kind: "operationError",
            message: `Programmer disconnected during ${operation === "erase" ? "erase" : operation === "verify" ? "verification" : "transfer"}.`,
            targetMayHaveChanged: destructive,
            requiresReconnect: true,
            checkPlacement: false,
        };
    }
    if ((destructive && steps?.verify !== false) || operation === "verify") {
        onProgress({
            jobId,
            phase: "verification",
            bytesDone: operation === "erase" ? null : total / 2,
            bytesTotal: operation === "erase" ? null : total,
        });
        await delay(240);
    }
    onProgress({ jobId, phase: "cleanup", bytesDone: null, bytesTotal: null });
    await delay(120);
    if (operation === "erase")
        return {
            kind: "success",
            message: "Code memory erased and checked blank.",
        };
    if (operation === "program" && steps?.verify === false)
        return {
            kind: "success",
            message: `Programmed all ${total} bytes. Not verified.`,
        };
    if (operation === "verify" || operation === "program") {
        if (scenario === "mismatch") {
            return {
                kind: "verificationMismatch",
                address: 0,
                expected: image?.id === "image" ? 0 : 255,
                actual: image?.id === "image" ? 255 : 0,
            };
        }
        return {
            kind: "success",
            message: `${operation === "program" ? "Programmed and verified" : "Verified"} all ${total} bytes.`,
        };
    }
    if (operation === "blankCheck") {
        return {
            kind: "blankCheck",
            blankValue: 0xff,
            firstNonBlankAddress: scenario === "blank" ? null : 1,
        };
    }
    return { kind: "readComplete", buffer: demoDump(scenario, request) };
}

function demoDump(scenario: DemoResponse, request: JobRequest): BufferMetadata {
    if (request.region === "data")
        return {
            id: "dump",
            revision: Date.now(),
            source: `${request.chipName} EEPROM dump`,
            size: 1024,
            crc32: scenario === "blank" ? "B83AFFF4" : "3F5A1C02",
            chipName: request.chipName,
            region: "data",
            format: null,
            layout: null,
        };
    return {
        id: "dump",
        revision: Date.now(),
        source: "SST39SF040 dump",
        size: 524288,
        crc32: scenario === "blank" ? demoBlankCrc32 : "F26E5571",
        chipName: "SST39SF040",
        region: "code",
        format: null,
        layout: null,
    };
}
