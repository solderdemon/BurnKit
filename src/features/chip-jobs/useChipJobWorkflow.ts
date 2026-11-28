import { useState, type Dispatch, type SetStateAction } from "react";
import type { Activity } from "../activity/StatusBar";
import { unavailable } from "../chips/demoCatalog";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    JobOperation,
    JobProgress,
    JobRequest,
    JobResult,
    ProgrammerStatus,
} from "../../shared/contracts";
import { hex } from "../../shared/format";
import {
    bufferCompatibility,
    chipJobError,
    type DemoResponse,
    operationLabels,
    runChipJob,
    simulateChipJob,
} from "./chipJobs";

type Setter<T> = Dispatch<SetStateAction<T>>;

export function useChipJobWorkflow({
    chip,
    buffer,
    busy,
    programmer,
    demo,
    scenario,
    setBusy,
    setProgress,
    setActivityLog,
    setDrawerOpen,
    setBuffers,
    setActiveBuffer,
    setObservedId,
    resetConnection,
    record,
}: {
    chip: ChipDetail | null;
    buffer: BufferMetadata | null;
    busy: boolean;
    programmer: ProgrammerStatus | null;
    demo: boolean;
    scenario: DemoResponse;
    setBusy: Setter<boolean>;
    setProgress: Setter<number | null>;
    setActivityLog: Setter<Activity[]>;
    setDrawerOpen: Setter<boolean>;
    setBuffers: Setter<BufferList>;
    setActiveBuffer: Setter<keyof BufferList>;
    setObservedId: Setter<Extract<JobResult, { kind: "chipId" }> | null>;
    resetConnection: () => void;
    record: (title: string, detail: string, state: Activity["state"]) => void;
}) {
    const [eraseOpen, setEraseOpen] = useState(false);
    const [destructiveConfirmed, setDestructiveConfirmed] = useState(false);
    const [placementOpen, setPlacementOpen] = useState(false);
    const [placementIssue, setPlacementIssue] = useState<{
        message: string;
        badPins: number[];
    }>();
    const [chipJobActive, setChipJobActive] = useState(false);
    const [programDialog, setProgramDialog] = useState<{
        chip: ChipDetail;
        image: BufferMetadata;
    } | null>(null);
    const [programLog, setProgramLog] = useState<string[]>([]);
    const [programCount, setProgramCount] = useState(0);
    const blockedReason = busy
        ? "The programmer is busy."
        : !chip
          ? "Select a chip first."
          : !programmer?.supported
            ? "Connect a supported T48 first."
            : null;
    function operationBlock(
        operation: JobOperation,
        image: BufferMetadata | null,
    ) {
        const capability = chip?.capabilities[operation];
        if (blockedReason) return blockedReason;
        if (!chip || !capability?.available)
            return capability?.reason ?? unavailable.reason;
        if (operation === "program" || operation === "verify") {
            return image
                ? bufferCompatibility(image, chip)
                : "Open a firmware image or select a chip dump first.";
        }
        return null;
    }

    async function runOperation(
        operation: JobOperation,
        image: BufferMetadata | null,
        confirmed = false,
    ) {
        if (!chip || operationBlock(operation, image)) return;
        const request: JobRequest = {
            operation,
            chipName: chip.name,
            connection: "zif",
            region: chip.fuseCount !== null ? "fuses" : "code",
            image: image && { id: image.id, revision: image.revision },
            confirmed,
        };
        const destructive = operation === "program" || operation === "erase";
        const programming = operation === "program";
        const preflight = "Checking programmer and chip…";
        if (programming) setProgramLog([preflight]);
        setBusy(true);
        setChipJobActive(true);
        setProgress(null);
        setPlacementIssue(undefined);
        const title = operationLabels[operation];
        const started = performance.now();
        record(title, preflight, "running");

        function progressChanged(update: JobProgress) {
            const { phase, bytesDone, bytesTotal } = update;
            const checkingBlank =
                phase === "verification" && bytesTotal === null;
            setProgress(
                bytesDone !== null && bytesTotal
                    ? Math.floor((bytesDone * 100) / bytesTotal)
                    : null,
            );
            const detail = {
                preflight,
                erase: "Erasing code memory…",
                transfer:
                    operation === "program"
                        ? "Writing code memory…"
                        : operation === "blankCheck"
                          ? "Checking for programmed bytes…"
                          : "Reading code memory…",
                verification: !checkingBlank
                    ? "Verifying code memory against the buffer…"
                    : "Checking erased code memory…",
                cleanup: "Ending programmer transaction…",
            }[phase];
            if (programming) {
                setProgramLog((current) =>
                    current[current.length - 1] === detail
                        ? current
                        : [...current, detail],
                );
            }
            setActivityLog((log) => {
                const current = log[log.length - 1];
                return current?.state === "running" && current.detail !== detail
                    ? [...log.slice(0, -1), { ...current, detail }]
                    : log;
            });
        }

        const finish = (detail: string, state: Activity["state"]) => {
            const seconds = ((performance.now() - started) / 1000).toFixed(1);
            const summary = `${detail} · ${seconds} s`;
            if (programming) setProgramLog((current) => [...current, summary]);
            else if (state === "error") setDrawerOpen(true);
            record(title, summary, state);
        };

        function showPlacement(message: string, badPins: number[] = []) {
            setPlacementIssue({ message, badPins });
            if (operation !== "program") setPlacementOpen(true);
        }

        try {
            const result = demo
                ? await simulateChipJob(request, scenario, progressChanged)
                : await runChipJob(request, progressChanged);
            switch (result.kind) {
                case "readComplete":
                    setBuffers((current) => ({
                        ...current,
                        dump: result.buffer,
                    }));
                    setActiveBuffer("dump");
                    finish(
                        `Read ${result.buffer.size.toLocaleString()} bytes from ${chip.name}.`,
                        "success",
                    );
                    break;
                case "chipId": {
                    setObservedId(result);
                    const detail = `${result.matches ? "ID matches." : "ID mismatch."} Expected ${hex(result.expected, 4)}, observed ${hex(result.observed, 4)}.`;
                    finish(detail, result.matches ? "success" : "error");
                    if (!result.matches) showPlacement(detail);
                    break;
                }
                case "blankCheck":
                    finish(
                        result.firstNonBlankAddress === null
                            ? `Code memory is blank (${hex(result.blankValue, 2)}).`
                            : `Code memory is non-blank. First non-blank byte at ${hex(result.firstNonBlankAddress, 8)}.`,
                        "success",
                    );
                    break;
                case "pinContact": {
                    setObservedId(null);
                    const detail = `Missing contact on chip pin${result.badPins.length === 1 ? "" : "s"} ${result.badPins.join(", ")}.`;
                    finish(detail, "error");
                    showPlacement(detail, result.badPins);
                    break;
                }
                case "success":
                    if (programming) setProgramCount((count) => count + 1);
                    finish(result.message, "success");
                    break;
                case "verificationMismatch": {
                    const address =
                        result.address === null
                            ? ""
                            : ` at ${hex(result.address, 8)}`;
                    const bytes =
                        result.expected === null || result.actual === null
                            ? ""
                            : ` Expected ${hex(result.expected, 2)}, read ${hex(result.actual, 2)}.`;
                    finish(
                        `Verification mismatch${address}.${bytes}${destructive ? " Chip contents may have changed." : ""}`,
                        "error",
                    );
                    break;
                }
                case "operationError":
                    if (result.requiresReconnect) resetConnection();
                    if (result.checkPlacement) showPlacement(result.message);
                    finish(
                        `${result.targetMayHaveChanged ? "Chip contents may have changed. " : ""}${result.message}`,
                        "error",
                    );
                    break;
            }
        } catch (reason) {
            const unknownOutcome =
                destructive &&
                !(
                    typeof reason === "object" &&
                    reason !== null &&
                    "reason" in reason
                );
            if (unknownOutcome) resetConnection();
            finish(
                `${chipJobError(reason)}${unknownOutcome ? " The job outcome is unknown. Chip contents may have changed." : ""}`,
                "error",
            );
        } finally {
            setBusy(false);
            setChipJobActive(false);
        }
    }

    function startOperation(operation: JobOperation) {
        if (operation === "program" && chip && buffer) {
            setProgramLog([]);
            setPlacementIssue(undefined);
            setProgramDialog({ chip, image: buffer });
        } else if (operation === "erase") {
            setDestructiveConfirmed(false);
            setEraseOpen(true);
        } else {
            void runOperation(
                operation,
                operation === "verify" ? buffer : null,
            );
        }
    }

    return {
        eraseOpen,
        setEraseOpen,
        destructiveConfirmed,
        setDestructiveConfirmed,
        placementOpen,
        setPlacementOpen,
        placementIssue,
        setPlacementIssue,
        chipJobActive,
        programDialog,
        setProgramDialog,
        programLog,
        programCount,
        setProgramCount,
        operationBlock,
        runOperation,
        startOperation,
    };
}
