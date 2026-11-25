import { CaretDown, CaretUp } from "@phosphor-icons/react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { chipNameParts } from "../features/chips/chipNames";
import SramDialog from "../features/diagnostics/SramDialog";
import ChipInspector from "../features/chips/ChipInspector";
import ChipPicker from "../features/chips/ChipPicker";
import { unavailable } from "../features/chips/demoCatalog";
import { hex } from "../shared/format";
import burnKitLogo from "../../src-tauri/icons/128x128.png";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    JobOperation,
    JobProgress,
    JobRequest,
    JobResult,
    ProgrammerStatus,
    SramReport,
} from "../shared/contracts";
import BufferWorkspace from "../features/buffers/BufferWorkspace";
import ConfirmationDialog, {
    type Confirmation,
} from "../features/chip-jobs/ConfirmationDialog";
import PlacementDialog from "../features/chips/PlacementDialog";
import {
    bufferCompatibility,
    chipJobError,
    type DemoResponse,
    operationLabels,
    runChipJob,
    simulateChipJob,
} from "../features/chip-jobs/chipJobs";
import "./App.css";

const demo = new URLSearchParams(window.location.search).get("demo") === "1";

type Activity = {
    title: string;
    detail: string;
    state: "running" | "success" | "error";
    time: string;
};

function App() {
    const [programmer, setProgrammer] = useState<ProgrammerStatus | null>(null);
    const [connectionMessage, setConnectionMessage] = useState("Not connected");
    const [busy, setBusy] = useState(false);
    const [pickerOpen, setPickerOpen] = useState(false);
    const [chip, setChip] = useState<ChipDetail | null>(null);
    const [inspectorOpen, setInspectorOpen] = useState(true);
    const [drawerOpen, setDrawerOpen] = useState(false);
    const [activity, setActivity] = useState<Activity | null>(null);
    const [diagnostics, setDiagnostics] = useState(false);
    const [confirmed, setConfirmed] = useState(false);
    const [progress, setProgress] = useState<number | null>(null);
    const [report, setReport] = useState<SramReport | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [copyMessage, setCopyMessage] = useState("");
    const [buffers, setBuffers] = useState<BufferList>({
        image: null,
        dump: null,
    });
    const [activeBuffer, setActiveBuffer] = useState<keyof BufferList>("image");
    const buffer = buffers[activeBuffer] ?? buffers.image ?? buffers.dump;
    const [confirmation, setConfirmation] = useState<Confirmation | null>(null);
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
    const operationMenu = useRef<HTMLDetailsElement>(null);
    const awaitingReconnect = useRef(false);

    useEffect(() => {
        function shortcuts(event: KeyboardEvent) {
            if (
                (event.metaKey || event.ctrlKey) &&
                event.key.toLowerCase() === "f"
            ) {
                event.preventDefault();
                if (!diagnostics && !placementOpen && !confirmation && !busy)
                    setPickerOpen(true);
            }
        }
        window.addEventListener("keydown", shortcuts);
        return () => window.removeEventListener("keydown", shortcuts);
    }, [diagnostics, placementOpen, confirmation, busy]);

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
                    setConnectionMessage("Disconnected");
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
                        setConnectionMessage("Disconnected");
                    } finally {
                        setBusy(false);
                    }
                }
            } catch {
                // USB enumeration errors do not imply that a connected device vanished.
            }
            if (active) timer = window.setTimeout(poll, 2000);
        }
        timer = window.setTimeout(poll, 2000);
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [busy, programmer]);

    function record(title: string, detail: string, state: Activity["state"]) {
        setCopyMessage("");
        setActivity({
            title,
            detail,
            state,
            time: new Date().toLocaleTimeString(),
        });
    }
    async function testSram() {
        setBusy(true);
        setError(null);
        setReport(null);
        setProgress(0);
        setDrawerOpen(true);
        record("SRAM test", "Writing and verifying patterns…", "running");
        try {
            let result: SramReport;
            if (demo) {
                await new Promise((resolve) =>
                    window.setTimeout(resolve, 1500),
                );
                result = {
                    firmware: "demo",
                    bytes: 524288,
                    patterns: ["00", "FF", "AA", "55", "Address"].map(
                        (name) => ({ name, mismatch: null }),
                    ),
                };
                setProgress(100);
            } else {
                const onProgress = new Channel<{
                    done: number;
                    total: number;
                }>();
                onProgress.onmessage = ({ done, total }) =>
                    setProgress(total ? Math.floor((done / total) * 100) : 0);
                result = await invoke<SramReport>("test_sram", {
                    confirmed,
                    onProgress,
                });
            }
            setReport(result);
            const passed = result.patterns.filter(
                (pattern) => !pattern.mismatch,
            ).length;
            record(
                "SRAM test complete",
                `${passed} / ${result.patterns.length} patterns passed`,
                passed === result.patterns.length ? "success" : "error",
            );
        } catch (reason) {
            setError(String(reason));
            record("SRAM test failed", String(reason), "error");
        } finally {
            setBusy(false);
            setConfirmed(false);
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
                : "Open a BIN image or select a chip dump first.";
        }
        return null;
    }

    function closeOperationMenu() {
        if (operationMenu.current?.open) {
            operationMenu.current.open = false;
            operationMenu.current.querySelector("summary")?.focus();
        }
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
            region: "code",
            image: image && { id: image.id, revision: image.revision },
            confirmed,
        };
        const destructive = operation === "program" || operation === "erase";
        setBusy(true);
        setChipJobActive(true);
        setProgress(null);
        setPlacementIssue(undefined);
        setDrawerOpen(true);
        const title = operationLabels[operation];
        const started = performance.now();
        record(title, "Checking programmer and chip…", "running");

        function progressChanged(update: JobProgress) {
            const { phase, bytesDone, bytesTotal } = update;
            setProgress(
                bytesDone !== null && bytesTotal
                    ? Math.floor((bytesDone * 100) / bytesTotal)
                    : null,
            );
            const detail = {
                preflight: "Checking programmer and chip…",
                erase: "Erasing code memory…",
                transfer:
                    operation === "program"
                        ? "Writing code memory…"
                        : operation === "blankCheck"
                          ? "Checking for programmed bytes…"
                          : "Reading code memory…",
                verification: bytesTotal
                    ? "Verifying code memory against the buffer…"
                    : "Checking erased code memory…",
                cleanup: "Ending programmer transaction…",
            }[phase];
            setActivity((current) =>
                current?.state === "running" ? { ...current, detail } : current,
            );
        }

        const finish = (detail: string, state: Activity["state"]) => {
            const seconds = ((performance.now() - started) / 1000).toFixed(1);
            record(title, `${detail} · ${seconds} s`, state);
        };

        function showPlacement(message: string, badPins: number[] = []) {
            setPlacementIssue({ message, badPins });
            setPlacementOpen(true);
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
        setConnectionMessage("Connection lost");
    }

    function operationButton(operation: JobOperation) {
        const label = operationLabels[operation];
        const reason = operationBlock(operation, buffer);
        return (
            <span title={reason ?? undefined}>
                <button
                    type="button"
                    disabled={reason !== null}
                    aria-label={reason ? `${label}: ${reason}` : label}
                    onClick={() => {
                        closeOperationMenu();
                        if (operation === "program" || operation === "erase") {
                            setDestructiveConfirmed(false);
                            setConfirmation({
                                operation,
                                image: operation === "program" ? buffer : null,
                            });
                        } else {
                            void runOperation(
                                operation,
                                operation === "verify" ? buffer : null,
                            );
                        }
                    }}
                >
                    {label}
                </button>
            </span>
        );
    }
    const selectedChipName = chip && chipNameParts(chip.name);
    return (
        <main className="app">
            <header className="topbar">
                <img
                    className="app-logo"
                    src={burnKitLogo}
                    alt="BurnKit"
                    width={28}
                    height={28}
                />
                <div
                    className="toolbar"
                    role="toolbar"
                    aria-label="Chip operations"
                >
                    <button
                        className="chip-button"
                        type="button"
                        disabled={busy}
                        onClick={() => setPickerOpen(true)}
                        aria-haspopup="dialog"
                        title={chip?.name}
                    >
                        {selectedChipName
                            ? [
                                  selectedChipName.partNumber,
                                  selectedChipName.packageName,
                              ]
                                  .filter(Boolean)
                                  .join(" · ")
                            : "Select a chip…"}
                        <CaretDown aria-hidden="true" />
                    </button>
                    <div className="toolbar-group">
                        {operationButton("read")}
                        {operationButton("verify")}
                        {operationButton("program")}
                    </div>
                    <details className="menu" ref={operationMenu}>
                        <summary aria-label="More operations">•••</summary>
                        <div className="menu-popover">
                            {operationButton("readId")}
                            {operationButton("blankCheck")}
                            {operationButton("erase")}
                            <hr />
                            <button
                                type="button"
                                disabled={busy}
                                onClick={() => {
                                    if (operationMenu.current)
                                        operationMenu.current.open = false;
                                    setDiagnostics(true);
                                }}
                            >
                                Diagnostics · SRAM test
                            </button>
                        </div>
                    </details>
                </div>
            </header>
            {demo && (
                <div className="demo-controls">
                    <span>Demo</span>
                    <button
                        type="button"
                        disabled={chipJobActive}
                        onClick={() => {
                            setProgrammer(null);
                            setObservedId(null);
                            setConnectionMessage("Disconnected");
                            setBusy(false);
                            record(
                                "Connection lost",
                                "Simulated disconnection.",
                                "error",
                            );
                            setDrawerOpen(true);
                        }}
                    >
                        Disconnected
                    </button>
                    <button
                        type="button"
                        disabled={chipJobActive}
                        onClick={() => {
                            setProgrammer({
                                model: "T48",
                                firmware: "demo",
                                supported: true,
                            });
                            setConnectionMessage("Connected");
                            setBusy(false);
                            record(
                                "Connection check",
                                "T48 · firmware demo",
                                "success",
                            );
                        }}
                    >
                        Ready
                    </button>
                    <button
                        type="button"
                        disabled={chipJobActive}
                        onClick={() => {
                            setBusy(true);
                            setProgrammer({
                                model: "T48",
                                firmware: "demo",
                                supported: true,
                            });
                            setConnectionMessage("Connected");
                            setProgress(42);
                            record(
                                "Simulated read",
                                "Transfer · 42%",
                                "running",
                            );
                            setDrawerOpen(true);
                        }}
                    >
                        Running
                    </button>
                    <button
                        type="button"
                        disabled={chipJobActive}
                        onClick={() => {
                            setBusy(false);
                            setProgrammer(null);
                            setObservedId(null);
                            setConnectionMessage("Disconnected");
                            record(
                                "Simulated read failed",
                                "Programmer disconnected during transfer.",
                                "error",
                            );
                            setDrawerOpen(true);
                        }}
                    >
                        Failed
                    </button>
                    <select
                        aria-label="Demo chip response"
                        value={scenario}
                        disabled={chipJobActive}
                        onChange={(event) =>
                            setScenario(event.target.value as DemoResponse)
                        }
                    >
                        <option value="normal">Used chip</option>
                        <option value="blank">Blank chip</option>
                        <option value="wrongId">ID mismatch</option>
                        <option value="badContact">Missing contact</option>
                        <option value="mismatch">Verification mismatch</option>
                        <option value="disconnect">USB disconnect</option>
                    </select>
                </div>
            )}
            <div className="workspace">
                <BufferWorkspace
                    chip={chip}
                    demo={demo}
                    modalOpen={
                        pickerOpen ||
                        diagnostics ||
                        placementOpen ||
                        confirmation !== null
                    }
                    buffers={buffers}
                    setBuffers={setBuffers}
                    buffer={buffer}
                    setActive={setActiveBuffer}
                />
                <ChipInspector
                    chip={chip}
                    observedId={observedId}
                    open={inspectorOpen}
                    onOpenChange={setInspectorOpen}
                    onPlacement={() => setPlacementOpen(true)}
                />
            </div>
            <footer className="statusbar">
                <div>
                    <span
                        className={`status-dot ${programmer?.supported ? "connected" : ""}`}
                    />{" "}
                    <strong role="status">{connectionMessage}</strong>
                    {programmer && (
                        <span className="muted"> · {programmer.model}</span>
                    )}
                </div>
                <button
                    type="button"
                    className="text-button"
                    aria-expanded={drawerOpen}
                    onClick={() => setDrawerOpen(!drawerOpen)}
                >
                    Activity {activity?.state === "running" ? "· Running" : ""}{" "}
                    {drawerOpen ? (
                        <CaretDown aria-hidden="true" />
                    ) : (
                        <CaretUp aria-hidden="true" />
                    )}
                </button>
            </footer>
            {drawerOpen && (
                <section className="activity" aria-label="Activity">
                    <div className="activity-heading">
                        <h2>Activity</h2>
                        <button
                            type="button"
                            className="text-button"
                            onClick={() => setDrawerOpen(false)}
                        >
                            Close
                        </button>
                    </div>
                    {activity ? (
                        <>
                            <div className="activity-line">
                                <strong>{activity.title}</strong>
                                <span className="muted">{activity.time}</span>
                            </div>
                            <p
                                role={
                                    activity.state === "error"
                                        ? "alert"
                                        : "status"
                                }
                            >
                                {activity.detail}
                            </p>
                            {activity.state === "running" &&
                                progress !== null && (
                                    <progress value={progress} max={100} />
                                )}
                            {activity.state === "running" &&
                                progress !== null && <span> {progress}%</span>}
                            <button
                                type="button"
                                className="text-button"
                                onClick={async () => {
                                    try {
                                        await navigator.clipboard.writeText(
                                            `${activity.title}: ${activity.detail}`,
                                        );
                                        setCopyMessage("Copied.");
                                    } catch {
                                        setCopyMessage(
                                            "Could not copy the result.",
                                        );
                                    }
                                }}
                            >
                                Copy result
                            </button>
                            <span role="status">{copyMessage}</span>
                        </>
                    ) : (
                        <p className="muted">No activity yet.</p>
                    )}
                </section>
            )}
            {placementOpen && chip?.placement && (
                <PlacementDialog
                    chip={{ ...chip, placement: chip.placement }}
                    placementIssue={placementIssue}
                    onClose={() => setPlacementOpen(false)}
                />
            )}
            <ChipPicker
                chip={chip}
                open={pickerOpen}
                demo={demo}
                onClose={() => setPickerOpen(false)}
                onSelect={(detail) => {
                    setChip(detail);
                    setObservedId(null);
                    setPlacementIssue(undefined);
                    setInspectorOpen(true);
                }}
            />
            {confirmation && chip && (
                <ConfirmationDialog
                    chip={chip}
                    confirmation={confirmation}
                    destructiveConfirmed={destructiveConfirmed}
                    operationBlock={operationBlock}
                    onClose={() => setConfirmation(null)}
                    onConfirmedChange={setDestructiveConfirmed}
                    onRun={runOperation}
                />
            )}
            {diagnostics && (
                <SramDialog
                    busy={busy}
                    confirmed={confirmed}
                    progress={progress}
                    error={error}
                    report={report}
                    onClose={() => setDiagnostics(false)}
                    onConfirmedChange={setConfirmed}
                    onTest={testSram}
                />
            )}
        </main>
    );
}
export default App;
