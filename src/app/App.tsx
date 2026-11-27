import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import ActivityPanel from "../features/activity/ActivityPanel";
import StatusBar, { type Activity } from "../features/activity/StatusBar";
import BufferWorkspace from "../features/buffers/BufferWorkspace";
import ConfirmationDialog from "../features/chip-jobs/ConfirmationDialog";
import {
    bufferCompatibility,
    chipJobError,
    type DemoResponse,
    operationLabels,
    runChipJob,
    simulateChipJob,
} from "../features/chip-jobs/chipJobs";
import ProgramDialog from "../features/chip-jobs/ProgramDialog";
import ChipInspector from "../features/chips/ChipInspector";
import ChipPicker from "../features/chips/ChipPicker";
import { unavailable } from "../features/chips/demoCatalog";
import PlacementDialog from "../features/chips/PlacementDialog";
import {
    type SramEntry,
    sramEntries,
} from "../features/diagnostics/sramCatalog";
import SramWorkspace from "../features/diagnostics/SramWorkspace";
import {
    runSramTest,
    type SramProfile,
    type SramTest,
    SramTestError,
} from "../features/diagnostics/sramTest";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    JobOperation,
    JobProgress,
    JobRequest,
    JobResult,
    ProgrammerStatus,
} from "../shared/contracts";
import { hex } from "../shared/format";
import DemoControls, { type DemoState } from "./DemoControls";
import Toolbar from "./Toolbar";
import "./App.css";

const demo = new URLSearchParams(window.location.search).get("demo") === "1";
const activityLimit = 200;

function App() {
    const [programmer, setProgrammer] = useState<ProgrammerStatus | null>(null);
    const [connectionMessage, setConnectionMessage] = useState("Not connected");
    const [busy, setBusy] = useState(false);
    const [pickerOpen, setPickerOpen] = useState(false);
    const [chip, setChip] = useState<ChipDetail | null>(null);
    const [sram, setSram] = useState<SramEntry | null>(null);
    const [inspectorOpen, setInspectorOpen] = useState(true);
    const [drawerOpen, setDrawerOpen] = useState(false);
    const [activityLog, setActivityLog] = useState<Activity[]>([]);
    const activity = activityLog[activityLog.length - 1] ?? null;
    const nextActivityId = useRef(0);
    const [progress, setProgress] = useState<number | null>(null);
    const [buffers, setBuffers] = useState<BufferList>({
        image: null,
        dump: null,
    });
    const [activeBuffer, setActiveBuffer] = useState<keyof BufferList>("image");
    const buffer = buffers[activeBuffer] ?? buffers.image ?? buffers.dump;
    const [eraseOpen, setEraseOpen] = useState(false);
    const [destructiveConfirmed, setDestructiveConfirmed] = useState(false);
    const [observedId, setObservedId] = useState<Extract<
        JobResult,
        { kind: "chipId" }
    > | null>(null);
    const [placementOpen, setPlacementOpen] = useState(false);
    const [placementIssue, setPlacementIssue] = useState<{
        message: string;
        badPins: number[];
    }>();
    const [scenario, setScenario] = useState<DemoResponse>("normal");
    const [chipJobActive, setChipJobActive] = useState(false);
    const [programDialog, setProgramDialog] = useState<{
        chip: ChipDetail;
        image: BufferMetadata;
    } | null>(null);
    const [programLog, setProgramLog] = useState<string[]>([]);
    const [programCount, setProgramCount] = useState(0);
    const awaitingReconnect = useRef(false);
    const firstPoll = useRef(true);

    useEffect(() => {
        function shortcuts(event: KeyboardEvent) {
            if (
                (event.metaKey || event.ctrlKey) &&
                event.key.toLowerCase() === "f"
            ) {
                event.preventDefault();
                if (!placementOpen && !eraseOpen && !programDialog && !busy)
                    setPickerOpen(true);
            }
        }
        window.addEventListener("keydown", shortcuts);
        return () => window.removeEventListener("keydown", shortcuts);
    }, [placementOpen, eraseOpen, programDialog, busy]);

    useEffect(() => {
        if (demo || busy) return;
        let active = true;
        let timer: number;
        async function poll() {
            try {
                const present = await invoke<boolean>("programmer_present");
                if (!active) return;
                if (!present) {
                    awaitingReconnect.current = false;
                    setProgrammer(null);
                    setConnectionMessage("Not connected");
                    setObservedId(null);
                } else if (!programmer && !awaitingReconnect.current) {
                    setBusy(true);
                    try {
                        const result =
                            await invoke<ProgrammerStatus>("check_programmer");
                        setProgrammer(result);
                        setConnectionMessage(
                            result.supported
                                ? "Connected"
                                : "Unsupported programmer",
                        );
                    } catch {
                        setConnectionMessage("Programmer not responding");
                    } finally {
                        setBusy(false);
                    }
                }
            } catch {
                // USB enumeration errors do not imply that a connected device vanished.
            }
            if (active) timer = window.setTimeout(poll, 2000);
        }
        timer = window.setTimeout(poll, firstPoll.current ? 0 : 2000);
        firstPoll.current = false;
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [busy, programmer]);

    function record(title: string, detail: string, state: Activity["state"]) {
        const entry: Activity = {
            id: nextActivityId.current++,
            title,
            detail,
            state,
            time: new Date().toLocaleTimeString(),
        };
        // A finished job replaces its own "running" entry.
        setActivityLog((log) =>
            [
                ...(log[log.length - 1]?.state === "running"
                    ? log.slice(0, -1)
                    : log),
                entry,
            ].slice(-activityLimit),
        );
    }
    async function testSram(
        profile: SramProfile,
        tests: SramTest[],
        onProgress: (percent: number | null) => void,
    ) {
        const started = performance.now();
        setBusy(true);
        setProgress(0);
        record(
            "SRAM test",
            `${profile.part} · Running selected tests…`,
            "running",
        );
        try {
            const result = await runSramTest(
                profile,
                tests,
                (percent) => {
                    setProgress(percent);
                    onProgress(percent);
                },
                demo ? scenario : undefined,
            );
            const passed = result.tests.filter(
                (test) => !test.failures.length,
            ).length;
            const seconds = ((performance.now() - started) / 1000).toFixed(1);
            record(
                "SRAM test complete",
                `${profile.part} · ${passed} / ${result.tests.length} tests passed · ${seconds} s · T48 firmware ${result.firmware}`,
                passed === result.tests.length ? "success" : "error",
            );
            return result;
        } catch (reason) {
            if (reason instanceof SramTestError && reason.requiresReconnect) {
                resetConnection();
            }
            record(
                "SRAM test interrupted",
                `${profile.part} · ${reason instanceof Error ? reason.message : String(reason)}`,
                "error",
            );
            throw reason;
        } finally {
            setBusy(false);
            setProgress(null);
        }
    }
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

    function resetConnection() {
        awaitingReconnect.current = true;
        setProgrammer(null);
        setObservedId(null);
        setConnectionMessage("Connection lost — reconnect the programmer");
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

    function simulateDemoState(state: DemoState) {
        const connected = state === "ready" || state === "running";
        setProgrammer(
            connected
                ? { model: "T48", firmware: "demo", supported: true }
                : null,
        );
        if (!connected) setObservedId(null);
        setConnectionMessage(connected ? "Connected" : "Not connected");
        setBusy(state === "running");
        if (state === "running") setProgress(42);
        if (state !== "ready") setDrawerOpen(true);
        const [title, detail, result] = (
            {
                disconnected: [
                    "Connection lost",
                    "Simulated disconnection.",
                    "error",
                ],
                ready: ["Connection check", "T48 · firmware demo", "success"],
                running: ["Simulated read", "Transfer · 42%", "running"],
                failed: [
                    "Simulated read failed",
                    "Programmer disconnected during transfer.",
                    "error",
                ],
            } as const
        )[state];
        record(title, detail, result);
    }

    return (
        <main className="app">
            <Toolbar
                chipName={chip?.name ?? sram?.name ?? null}
                mode={sram ? "test" : "program"}
                busy={busy}
                inspectorOpen={inspectorOpen}
                blockedReason={(operation) => operationBlock(operation, buffer)}
                onPickChip={() => setPickerOpen(true)}
                onOperation={startOperation}
                onToggleInspector={() => setInspectorOpen(!inspectorOpen)}
            />
            {demo && (
                <DemoControls
                    disabled={chipJobActive}
                    scenario={scenario}
                    onState={simulateDemoState}
                    onScenario={setScenario}
                />
            )}
            <div className="workspace">
                {sram ? (
                    <SramWorkspace
                        key={sram.name}
                        profile={sram.profile}
                        busy={busy}
                        firmware={demo ? "demo" : programmer?.firmware}
                        connectionMessage={
                            demo || programmer?.supported
                                ? null
                                : "Connect a T48 to run tests."
                        }
                        onTest={testSram}
                    />
                ) : (
                    <BufferWorkspace
                        chip={chip}
                        demo={demo}
                        modalOpen={
                            pickerOpen ||
                            placementOpen ||
                            eraseOpen ||
                            programDialog !== null
                        }
                        buffers={buffers}
                        setBuffers={setBuffers}
                        buffer={buffer}
                        setActive={setActiveBuffer}
                    />
                )}
                {inspectorOpen && !sram && (
                    <ChipInspector
                        chip={chip}
                        observedId={observedId}
                        onPlacement={() => setPlacementOpen(true)}
                    />
                )}
            </div>
            {drawerOpen && (
                <ActivityPanel
                    entries={activityLog}
                    progress={progress}
                    onClear={() => setActivityLog([])}
                    onClose={() => setDrawerOpen(false)}
                />
            )}
            <StatusBar
                programmer={programmer}
                connectionMessage={connectionMessage}
                activity={activity}
                progress={progress}
                drawerOpen={drawerOpen}
                onToggleDrawer={() => setDrawerOpen(!drawerOpen)}
            />
            {placementOpen && chip?.placement && (
                <PlacementDialog
                    chip={{ ...chip, placement: chip.placement }}
                    placementIssue={placementIssue}
                    onClose={() => setPlacementOpen(false)}
                />
            )}
            <ChipPicker
                selectedName={chip?.name ?? sram?.name}
                open={pickerOpen}
                demo={demo}
                pinned={sramEntries}
                onClose={() => setPickerOpen(false)}
                onSelectPinned={(entry) => {
                    const next = sramEntries.find(
                        ({ name }) => name === entry.name,
                    );
                    if (!next) return;
                    setSram(next);
                    setChip(null);
                    setProgramCount(0);
                    setObservedId(null);
                    setPlacementIssue(undefined);
                }}
                onSelect={(detail) => {
                    if (detail.name !== chip?.name) setProgramCount(0);
                    setSram(null);
                    setChip(detail);
                    setObservedId(null);
                    setPlacementIssue(undefined);
                    setInspectorOpen(true);
                }}
            />
            {eraseOpen && chip && (
                <ConfirmationDialog
                    chip={chip}
                    destructiveConfirmed={destructiveConfirmed}
                    blocked={operationBlock("erase", null) !== null}
                    onClose={() => setEraseOpen(false)}
                    onConfirmedChange={setDestructiveConfirmed}
                    onRun={runOperation}
                />
            )}
            {programDialog && (
                <ProgramDialog
                    chip={programDialog.chip}
                    image={programDialog.image}
                    running={chipJobActive}
                    log={programLog}
                    state={programLog.length ? activity?.state : undefined}
                    demo={demo}
                    progress={progress}
                    badPins={placementIssue?.badPins}
                    count={programCount}
                    onClose={() => setProgramDialog(null)}
                    nextBlocked={operationBlock("program", programDialog.image)}
                    onNext={() =>
                        void runOperation("program", programDialog.image, true)
                    }
                />
            )}
        </main>
    );
}
export default App;
