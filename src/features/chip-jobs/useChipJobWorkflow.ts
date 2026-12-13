import { useTranslation } from "../../shared/i18n";
import { useState, type Dispatch, type SetStateAction } from "react";
import type { Activity } from "../activity/StatusBar";
import { unavailable } from "../chips/demoCatalog";
import type {
    SerialPatch,
    BufferList,
    BufferMetadata,
    ChipDetail,
    ConfigReport,
    ConfigWrite,
    JobOperation,
    JobProgress,
    JobRequest,
    JobResult,
    LogicReport,
    MemoryRegion,
    ProgrammerStatus,
    ProgramOptions,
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
import { configSummary } from "../mcu-config/mcuConfig";
import { contactSummary } from "./contactCheck";
import { phaseDetail, preflightDetail } from "./jobPhases";
import { unstableSummary } from "./stableRead";
import type { PlacementIssue } from "../chips/PlacementDialog";
import type { ChipConnection } from "../chips/chipConnection";
import { noProgramCount } from "./batch";

type Setter<T> = Dispatch<SetStateAction<T>>;

export interface RunOptions {
    /** The destructive confirmation. */
    confirmed?: boolean;
    /** Set for a stable read. */
    passes?: number;
    /** The steps of a Program job. */
    program?: ProgramOptions;
    /** The values of a Write Config job. */
    config?: ConfigWrite;
    /** The serial number of a Program job. */
    serial?: SerialPatch;
}

/** A programming log line: the seconds since the job started, and what began. */
function logLine(elapsed: number, detail: string) {
    return `${(elapsed / 1000).toFixed(1).padStart(5)}  ${detail}`;
}

/** The operations that use the selected code or data region. */
const regionOperations: JobOperation[] = ["read", "verify", "program"];

export function useChipJobWorkflow({
    chip,
    connection,
    region,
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
    /** The chip as the selected connection sees it. */
    chip: ChipDetail | null;
    connection: ChipConnection;
    /** The selected region: the EEPROM only where the chip has one. */
    region: MemoryRegion;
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
    const [programCount, setProgramCount] = useState(noProgramCount);
    const countProgram = (passed: boolean) =>
        setProgramCount((count) =>
            passed
                ? { ...count, passed: count.passed + 1 }
                : { ...count, failed: count.failed + 1 },
        );
    const [logicReport, setLogicReport] = useState<LogicReport | null>(null);
    /** The last configuration read from or written to a chip, by name. */
    const [configReport, setConfigReport] = useState<
        (ConfigReport & { chipName: string }) | null
    >(null);
    const blockedReason = busy
        ? t("operations.theProgrammerIsBusy")
        : !chip
          ? t("operations.selectAChipFirst")
          : !programmer?.supported
            ? t("operations.connectASupportedT48First")
            : null;
    /** Why the chip cannot run the operation, whatever the image. */
    function chipBlock(operation: JobOperation) {
        const capability = chip?.capabilities[operation];
        if (blockedReason) return blockedReason;
        if (!chip || !capability?.available)
            return t(capability?.reason ?? unavailable.reason);
        if (region === "data" && operation === "blankCheck")
            return t("operations.codeMemoryOnly");
        return null;
    }

    function operationBlock(
        operation: JobOperation,
        image: BufferMetadata | null,
    ) {
        const blocked = chipBlock(operation);
        if (blocked || !chip) return blocked;
        if (operation === "program" || operation === "verify") {
            return image
                ? bufferCompatibility(image, chip, t, region)
                : t("operations.imageRequired");
        }
        return null;
    }

    async function runOperation(
        operation: JobOperation,
        image: BufferMetadata | null,
        { confirmed = false, passes, program, config, serial }: RunOptions = {},
    ) {
        if (!chip || operationBlock(operation, image)) return;
        const destructive =
            operation === "program" ||
            operation === "erase" ||
            operation === "writeConfig";
        const request: JobRequest = {
            operation,
            chipName: chip.name,
            connection: connection.method,
            ...(connection.method === "icsp" && connection.icspPower
                ? { icspPower: true }
                : {}),
            region:
                chip.fuseCount !== null
                    ? "fuses"
                    : regionOperations.includes(operation)
                      ? region
                      : "code",
            image: image && { id: image.id, revision: image.revision },
            confirmed,
            ...(passes ? { passes } : {}),
            ...(program ? { program } : {}),
            ...(config ? { config } : {}),
            ...(serial ? { serial } : {}),
        };
        const programming = operation === "program";
        const preflight = preflightDetail(operation, t);
        if (programming) {
            setProgramLog([logLine(0, preflight)]);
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
        let lastDetail = preflight;
        const appendLog = (detail: string) => {
            const line = logLine(performance.now() - started, detail);
            setProgramLog((current) => [...current, line]);
        };
        record(title, preflight, "running");

        function progressChanged(update: JobProgress) {
            const { bytesDone, bytesTotal } = update;
            setProgress(
                bytesDone !== null && bytesTotal
                    ? Math.floor((bytesDone * 100) / bytesTotal)
                    : null,
            );
            const detail = phaseDetail(operation, update, t, request.region);
            if (programming) {
                if (detail !== lastDetail) appendLog(detail);
                lastDetail = detail;
            }
            setActivityLog((log) => {
                const current = log[log.length - 1];
                return current?.state === "running" && current.detail !== detail
                    ? [...log.slice(0, -1), { ...current, detail }]
                    : log;
            });
        }

        const finish = (
            detail: string,
            state: Activity["state"],
            openLog = true,
        ) => {
            const seconds = ((performance.now() - started) / 1000).toFixed(1);
            const summary = `${detail} · ${seconds} ${t("app.seconds")}`;
            if (programming) {
                appendLog(detail);
                setProgramState(state);
            } else if (state === "error" && openLog) {
                setDrawerOpen(true);
            }
            record(title, summary, state);
        };

        function showPlacement(issue: PlacementIssue) {
            setPlacementIssue(issue);
            if (!programming) setPlacementOpen(true);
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
                    // The vector table shows the failure, so the log stays closed.
                    finish(detail, report.passed ? "success" : "error", false);
                    // The workspace shows the pins; the dialog opens on request.
                    if (!report.passed)
                        setPlacementIssue({
                            message: detail,
                            badPins: report.failingPins,
                            badPinsLabel: failingPinsLabel,
                        });
                    break;
                }
                case "configuration": {
                    const { kind: _, ...report } = result;
                    setConfigReport({ ...report, chipName: chip.name });
                    finish(
                        configSummary(report, operation === "writeConfig", t),
                        report.unset.length > 0 ? "error" : "success",
                        false,
                    );
                    break;
                }
                case "logicAutoFind":
                case "spiDetect":
                    // Auto-find and SPI autodetect run from their own dialogs.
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
                    if (programming) countProgram(true);
                    // A Program job with a serial number names it last.
                    const [, message, serialLabel] =
                        /^(.*?)(?: Serial (\S+)\.)?$/.exec(result.message) ??
                        [];
                    const bytes = message.match(
                        /^(Programmed and verified|Verified) all (\d+) bytes\.$/,
                    );
                    const detail = bytes
                        ? t(
                              bytes[1] === "Verified"
                                  ? "Verified all {{count}} bytes."
                                  : "Programmed and verified all {{count}} bytes.",
                              { count: bytes[2] },
                          )
                        : t(message);
                    finish(
                        serialLabel
                            ? `${detail} ${t("operations.serialWritten", { serial: serialLabel })}`
                            : detail,
                        "success",
                    );
                    break;
                }
                case "verificationMismatch": {
                    if (programming) countProgram(false);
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
                    if (programming && result.targetMayHaveChanged)
                        countProgram(false);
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

    function openProgram(image: BufferMetadata) {
        if (!chip || operationBlock("program", image)) return;
        setProgramLog([]);
        setProgramState(undefined);
        setPlacementIssue(undefined);
        setProgramDialog({ chip, image });
    }

    function startOperation(operation: JobOperation) {
        if (operation === "program") {
            if (buffer) openProgram(buffer);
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
        configReport,
        chipBlock,
        operationBlock,
        runOperation,
        openProgram,
        startOperation,
    };
}
