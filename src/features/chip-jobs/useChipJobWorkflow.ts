import { useTranslation } from "../../shared/i18n";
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
import { unstableSummary } from "./stableRead";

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
    const t = useTranslation();
    const [eraseOpen, setEraseOpen] = useState(false);
    const [stableReadOpen, setStableReadOpen] = useState(false);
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
        ? t("operations.theProgrammerIsBusy")
        : !chip
          ? t("operations.selectAChipFirst")
          : !programmer?.supported
            ? t("operations.connectASupportedT48First")
            : null;
    function operationBlock(
        operation: JobOperation,
        image: BufferMetadata | null,
    ) {
        const capability = chip?.capabilities[operation];
        if (blockedReason) return blockedReason;
        if (!chip || !capability?.available)
            return t(capability?.reason ?? unavailable.reason);
        if (operation === "program" || operation === "verify") {
            return image
                ? bufferCompatibility(image, chip, t)
                : t("operations.imageRequired");
        }
        return null;
    }

    async function runOperation(
        operation: JobOperation,
        image: BufferMetadata | null,
        confirmed = false,
        passes?: number,
    ) {
        if (!chip || operationBlock(operation, image)) return;
        const request: JobRequest = {
            operation,
            chipName: chip.name,
            connection: "zif",
            region: chip.fuseCount !== null ? "fuses" : "code",
            image: image && { id: image.id, revision: image.revision },
            confirmed,
            ...(passes ? { passes } : {}),
        };
        const destructive = operation === "program" || operation === "erase";
        const programming = operation === "program";
        const preflight = t("operations.checkingProgrammerAndChip");
        if (programming) setProgramLog([preflight]);
        setBusy(true);
        setChipJobActive(true);
        setProgress(null);
        setPlacementIssue(undefined);
        const title = passes
            ? t("operations.stableRead")
            : t(operationLabels[operation]);
        const started = performance.now();
        record(title, preflight, "running");

        function progressChanged(update: JobProgress) {
            const { phase, bytesDone, bytesTotal, pass, passCount } = update;
            const checkingBlank =
                phase === "verification" && bytesTotal === null;
            setProgress(
                bytesDone !== null && bytesTotal
                    ? Math.floor((bytesDone * 100) / bytesTotal)
                    : null,
            );
            const detail = {
                preflight,
                erase: t("operations.erasingCodeMemory"),
                transfer:
                    operation === "program"
                        ? t("operations.writingCodeMemory")
                        : operation === "blankCheck"
                          ? t("operations.checkingForProgrammedBytes")
                          : pass && passCount
                            ? t("operations.readingPass", {
                                  pass,
                                  count: passCount,
                              })
                            : t("operations.readingCodeMemory"),
                verification: !checkingBlank
                    ? t("operations.verifyingBuffer")
                    : t("operations.checkingErasedCodeMemory"),
                cleanup: t("operations.endingProgrammerTransaction"),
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
            const summary = `${detail} · ${seconds} ${t("app.seconds")}`;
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
                        t(
                            result.buffer.stablePasses
                                ? "operations.stableReadComplete"
                                : "operations.readBytesFrom",
                            {
                                count: result.buffer.size.toLocaleString(),
                                chip: chip.name,
                                passes: result.buffer.stablePasses ?? 1,
                            },
                        ),
                        "success",
                    );
                    break;
                case "unstableRead":
                    finish(unstableSummary(result, t), "error");
                    break;
                case "chipId": {
                    setObservedId(result);
                    const detail = t(
                        "{{result}} Expected {{expected}}, observed {{observed}}.",
                        {
                            result: t(
                                result.matches ? "ID matches." : "ID mismatch.",
                            ),
                            expected: hex(result.expected, 4),
                            observed: hex(result.observed, 4),
                        },
                    );
                    finish(detail, result.matches ? "success" : "error");
                    if (!result.matches) showPlacement(detail);
                    break;
                }
                case "blankCheck":
                    finish(
                        result.firstNonBlankAddress === null
                            ? t("operations.codeMemoryIsBlank", {
                                  value: hex(result.blankValue, 2),
                              })
                            : t(
                                  "Code memory is non-blank. First non-blank byte at {{address}}.",
                                  {
                                      address: hex(
                                          result.firstNonBlankAddress,
                                          8,
                                      ),
                                  },
                              ),
                        "success",
                    );
                    break;
                case "pinContact": {
                    setObservedId(null);
                    const detail = t("operations.missingContactOnChipPins", {
                        pins: result.badPins.join(", "),
                    });
                    finish(detail, "error");
                    showPlacement(detail, result.badPins);
                    break;
                }
                case "success": {
                    if (programming) setProgramCount((count) => count + 1);
                    const bytes = result.message.match(
                        /^(Programmed and verified|Verified) all (\d+) bytes\.$/,
                    );
                    finish(
                        bytes
                            ? t(
                                  bytes[1] === "Verified"
                                      ? "Verified all {{count}} bytes."
                                      : "Programmed and verified all {{count}} bytes.",
                                  { count: bytes[2] },
                              )
                            : t(result.message),
                        "success",
                    );
                    break;
                }
                case "verificationMismatch": {
                    const address =
                        result.address === null
                            ? ""
                            : t("operations.atAddress", {
                                  address: hex(result.address, 8),
                              });
                    const bytes =
                        result.expected === null || result.actual === null
                            ? ""
                            : t("operations.expectedAndRead", {
                                  expected: hex(result.expected, 2),
                                  actual: hex(result.actual, 2),
                              });
                    finish(
                        t(
                            "Verification mismatch{{address}}.{{bytes}}{{warning}}",
                            {
                                address,
                                bytes,
                                warning: destructive
                                    ? t("operations.chipContentsMayHaveChanged")
                                    : "",
                            },
                        ),
                        "error",
                    );
                    break;
                }
                case "operationError":
                    if (result.requiresReconnect) resetConnection();
                    if (result.checkPlacement) showPlacement(result.message);
                    finish(
                        `${result.targetMayHaveChanged ? `${t("operations.chipContentsMayHaveChanged").trim()} ` : ""}${t(result.message)}`,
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
                `${t(chipJobError(reason))}${unknownOutcome ? t("operations.theJobOutcomeIsUnknown") : ""}`,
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
        stableReadOpen,
        setStableReadOpen,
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
