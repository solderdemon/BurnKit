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
    LogicReport,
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
import { failingPinsLabel, logicSummary } from "../logic-test/logicTest";
import { contactSummary } from "./contactCheck";
import { phaseDetail, preflightDetail } from "./jobPhases";
import { unstableSummary } from "./stableRead";
import type { PlacementIssue } from "../chips/PlacementDialog";

type Setter<T> = Dispatch<SetStateAction<T>>;

export type ProgramCheck = "checkContacts" | "readId" | "blankCheck";
export type ProgramCheckResult = {
    detail: string;
    state: Activity["state"];
};

export interface RunOptions {
    onProgramCheck?: (result: ProgramCheckResult) => void;
    /** The destructive confirmation. */
    confirmed?: boolean;
    /** Set for a stable read. */
    passes?: number;
}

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
    const [placementIssue, setPlacementIssue] = useState<PlacementIssue>();
    const [chipJobActive, setChipJobActive] = useState(false);
    const [programDialog, setProgramDialog] = useState<{
        chip: ChipDetail;
        image: BufferMetadata;
    } | null>(null);
    const [programLog, setProgramLog] = useState<string[]>([]);
    const [programState, setProgramState] = useState<Activity["state"]>();
    const [programCount, setProgramCount] = useState(0);
    const [logicReport, setLogicReport] = useState<LogicReport | null>(null);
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
        { confirmed = false, passes, onProgramCheck }: RunOptions = {},
    ) {
        if (!chip || operationBlock(operation, image)) return;
        const destructive = operation === "program" || operation === "erase";
        const request: JobRequest = {
            operation,
            chipName: chip.name,
            connection: "zif",
            region: chip.fuseCount !== null ? "fuses" : "code",
            image: image && { id: image.id, revision: image.revision },
            confirmed,
            ...(passes ? { passes } : {}),
        };
        const programming = operation === "program";
        const preflight = preflightDetail(operation, t);
        if (programming) {
            setProgramLog([preflight]);
            setProgramState("running");
        }
        setBusy(true);
        setChipJobActive(true);
        setProgress(null);
        setPlacementIssue(undefined);
        if (operation === "logicTest") setLogicReport(null);
        const title = passes
            ? t("operations.stableRead")
            : t(operationLabels[operation]);
        const started = performance.now();
        record(title, preflight, "running");

        function progressChanged(update: JobProgress) {
            const { bytesDone, bytesTotal } = update;
            setProgress(
                bytesDone !== null && bytesTotal
                    ? Math.floor((bytesDone * 100) / bytesTotal)
                    : null,
            );
            const detail = phaseDetail(operation, update, t);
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
            if (programming) {
                setProgramLog((current) => [...current, summary]);
                setProgramState(state);
            } else if (onProgramCheck) {
                onProgramCheck({ detail, state });
            } else if (state === "error") {
                setDrawerOpen(true);
            }
            record(title, summary, state);
        };

        function showPlacement(issue: PlacementIssue) {
            setPlacementIssue(issue);
            if (!programming && !onProgramCheck) setPlacementOpen(true);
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
                case "logicTest": {
                    const { kind: _, ...report } = result;
                    const detail = logicSummary(report, t);
                    setLogicReport(report);
                    finish(detail, report.passed ? "success" : "error");
                    // The workspace shows the pins; the dialog opens on request.
                    if (!report.passed)
                        setPlacementIssue({
                            message: detail,
                            badPins: report.failingPins,
                            badPinsLabel: failingPinsLabel,
                        });
                    break;
                }
                case "logicAutoFind":
                    // Auto-find runs from its own dialog.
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
                    if (!result.matches)
                        showPlacement({ message: detail, badPins: [] });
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
                    const summary = contactSummary(result, t);
                    finish(summary.detail, summary.state);
                    if (summary.placement) showPlacement(summary.placement);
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
                    if (result.checkPlacement)
                        showPlacement({ message: result.message, badPins: [] });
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
            setProgramState(undefined);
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
        programState,
        programCount,
        setProgramCount,
        logicReport,
        setLogicReport,
        operationBlock,
        runOperation,
        startOperation,
    };
}
