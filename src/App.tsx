import {
    CaretDown,
    CaretLeft,
    CaretRight,
    CaretUp,
    X,
} from "@phosphor-icons/react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { type ReactNode, useEffect, useRef, useState } from "react";
import burnKitLogo from "../src-tauri/icons/128x128.png";
import type {
    BufferList,
    BufferMetadata,
    CatalogEntry,
    ChipDetail,
    JobOperation,
    JobProgress,
    JobRequest,
    JobResult,
    ProgrammerStatus,
    SramReport,
} from "./contracts";
import BufferWorkspace from "./BufferWorkspace";
import SocketDiagram from "./SocketDiagram";
import {
    bufferCompatibility,
    bufferPadding,
    chipJobError,
    type DemoResponse,
    operationLabels,
    runChipJob,
    simulateChipJob,
} from "./chipJobs";
import "./App.css";

const demo = new URLSearchParams(window.location.search).get("demo") === "1";
const demoEntries: CatalogEntry[] = [
    { name: "SST39SF040", manufacturer: "Microchip" },
    { name: "W25Q64FV (DIP8)", manufacturer: "Winbond" },
    { name: "AT28C256 (DIP28)", manufacturer: "Microchip" },
];
const unavailable = {
    available: false,
    reason: "This chip and operation have not been validated on a T48.",
};
function demoChip(entry: CatalogEntry): ChipDetail {
    const supported = entry.name === "SST39SF040";
    const read = supported ? { available: true, reason: "" } : unavailable;
    return {
        ...entry,
        codeMemoryBytes: supported
            ? 524288
            : entry.name.startsWith("W25")
              ? 8388608
              : 32768,
        pinCount: supported ? 32 : entry.name.startsWith("W25") ? 8 : 28,
        adapterCode: 0,
        expectedId: supported ? 0xbfb7 : null,
        placement: supported
            ? {
                  socketPins: 40,
                  chipPinToSocket: Array.from(
                      { length: 32 },
                      (_, index) => index + (index < 16 ? 1 : 9),
                  ),
              }
            : null,
        capabilities: {
            read,
            readId: read,
            blankCheck: read,
            program: read,
            erase: read,
            verify: read,
        },
    };
}
const hex = (value: number, width: number) =>
    `0x${value.toString(16).toUpperCase().padStart(width, "0")}`;
const size = (bytes: number) =>
    bytes >= 1048576
        ? `${bytes / 1048576} MiB`
        : bytes >= 1024
          ? `${bytes / 1024} KiB`
          : `${bytes} bytes`;

type DestructiveOperation = Extract<JobOperation, "program" | "erase">;

type Activity = {
    title: string;
    detail: string;
    state: "running" | "success" | "error";
    time: string;
};

function WorkspaceDialog({
    titleId,
    onClose,
    children,
}: {
    titleId: string;
    onClose: () => void;
    children: ReactNode;
}) {
    const ref = useRef<HTMLDialogElement>(null);
    useEffect(() => {
        const dialog = ref.current;
        const previousFocus = document.activeElement;
        dialog?.showModal();
        dialog
            ?.querySelector<HTMLInputElement>('input[type="search"]')
            ?.focus();
        return () => {
            dialog?.close();
            if (previousFocus instanceof HTMLElement) previousFocus.focus();
        };
    }, []);

    return (
        <dialog
            ref={ref}
            className="dialog"
            aria-labelledby={titleId}
            onKeyDown={(event) => {
                if (event.key === "Escape") {
                    event.preventDefault();
                    onClose();
                }
            }}
            onCancel={(event) => {
                event.preventDefault();
                onClose();
            }}
        >
            {children}
        </dialog>
    );
}

function App() {
    const [programmer, setProgrammer] = useState<ProgrammerStatus | null>(null);
    const [connectionMessage, setConnectionMessage] = useState("Not connected");
    const [busy, setBusy] = useState(false);
    const [pickerOpen, setPickerOpen] = useState(false);
    const [query, setQuery] = useState("");
    const [entries, setEntries] = useState<CatalogEntry[]>([]);
    const [catalogMessage, setCatalogMessage] = useState("");
    const [chip, setChip] = useState<ChipDetail | null>(null);
    const [inspectorOpen, setInspectorOpen] = useState(true);
    const [drawerOpen, setDrawerOpen] = useState(false);
    const [activity, setActivity] = useState<Activity | null>(null);
    const [diagnostics, setDiagnostics] = useState(false);
    const [confirmed, setConfirmed] = useState(false);
    const [progress, setProgress] = useState<number | null>(null);
    const [report, setReport] = useState<SramReport | null>(null);
    const [error, setError] = useState<string | null>(null);
    const selection = useRef(0);
    const [loadingChip, setLoadingChip] = useState(false);
    const [copyMessage, setCopyMessage] = useState("");
    const [buffers, setBuffers] = useState<BufferList>({
        image: null,
        dump: null,
    });
    const [activeBuffer, setActiveBuffer] = useState<keyof BufferList>("image");
    const buffer = buffers[activeBuffer] ?? buffers.image ?? buffers.dump;
    const [confirmation, setConfirmation] = useState<{
        operation: DestructiveOperation;
        image: BufferMetadata | null;
    } | null>(null);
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

    useEffect(() => {
        if (!pickerOpen) return;
        setEntries([]);
        let active = true;
        setCatalogMessage("Searching catalog…");
        const timer = window.setTimeout(async () => {
            try {
                const result = demo
                    ? demoEntries.filter((entry) =>
                          `${entry.name} ${entry.manufacturer}`
                              .toLowerCase()
                              .includes(query.trim().toLowerCase()),
                      )
                    : await invoke<CatalogEntry[]>("search_catalog", { query });
                if (active) {
                    setEntries(result);
                    setCatalogMessage(
                        result.length ? "" : "No matching chips found.",
                    );
                }
            } catch (reason) {
                if (active) {
                    setEntries([]);
                    setCatalogMessage(`Catalog unavailable: ${String(reason)}`);
                }
            }
        }, 150);
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [pickerOpen, query]);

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

    function closePicker() {
        selection.current += 1;
        setLoadingChip(false);
        setPickerOpen(false);
    }

    async function selectChip(entry: CatalogEntry) {
        const request = ++selection.current;
        setLoadingChip(true);
        try {
            const detail = demo
                ? demoChip(entry)
                : await invoke<ChipDetail>("chip_detail", { name: entry.name });
            if (request !== selection.current) return;
            setChip(detail);
            setObservedId(null);
            setPlacementIssue(undefined);
            setInspectorOpen(true);
            closePicker();
            setCatalogMessage("");
        } catch (reason) {
            if (request !== selection.current) return;
            setLoadingChip(false);
            setCatalogMessage(`Could not load chip: ${String(reason)}`);
        }
    }
    function record(title: string, detail: string, state: Activity["state"]) {
        setCopyMessage("");
        setActivity({
            title,
            detail,
            state,
            time: new Date().toLocaleTimeString(),
        });
    }
    async function checkProgrammer() {
        setBusy(true);
        setConnectionMessage("Searching for a programmer…");
        try {
            const result = demo
                ? { model: "T48", firmware: "demo", supported: true }
                : await invoke<ProgrammerStatus>("check_programmer");
            setProgrammer(result);
            setConnectionMessage(
                result.supported ? "Connected" : "Unsupported programmer",
            );
            record(
                "Connection check",
                `${result.model} · firmware ${result.firmware}`,
                "success",
            );
        } catch (reason) {
            setProgrammer(null);
            setConnectionMessage("Disconnected");
            setObservedId(null);
            record("Connection check failed", String(reason), "error");
            setDrawerOpen(true);
        } finally {
            setBusy(false);
        }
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
    const passed =
        report?.patterns.filter((pattern) => !pattern.mismatch).length ?? 0;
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
                    >
                        {chip?.name ?? "Select a chip…"}{" "}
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
                {inspectorOpen && (
                    <aside
                        className="inspector"
                        aria-labelledby="inspector-title"
                    >
                        <div className="section-bar">
                            <h2 id="inspector-title">Chip inspector</h2>
                            <button
                                className="icon-button"
                                type="button"
                                onClick={() => setInspectorOpen(false)}
                                aria-label="Collapse inspector"
                            >
                                <CaretRight size={22} aria-hidden="true" />
                            </button>
                        </div>
                        {chip ? (
                            <>
                                <h3>{chip.name}</h3>
                                <p className="muted">
                                    {chip.manufacturer ||
                                        "Manufacturer unknown"}
                                </p>
                                <dl>
                                    <div>
                                        <dt>Memory</dt>
                                        <dd>{size(chip.codeMemoryBytes)}</dd>
                                    </div>
                                    <div>
                                        <dt>Package pins</dt>
                                        <dd>{chip.pinCount || "Unknown"}</dd>
                                    </div>
                                    <div>
                                        <dt>Connection</dt>
                                        <dd>ZIF socket</dd>
                                    </div>
                                    <div>
                                        <dt>Expected ID</dt>
                                        <dd>
                                            {chip.expectedId === null
                                                ? "Not available"
                                                : hex(chip.expectedId, 4)}
                                        </dd>
                                    </div>
                                    {observedId && (
                                        <div>
                                            <dt>Observed ID</dt>
                                            <dd>
                                                {hex(observedId.observed, 4)} ·{" "}
                                                {observedId.matches
                                                    ? "Match"
                                                    : "Mismatch"}
                                            </dd>
                                        </div>
                                    )}
                                    <div>
                                        <dt>Adapter</dt>
                                        <dd>
                                            {chip.placement
                                                ? "None"
                                                : chip.adapterCode ||
                                                  "Not specified"}
                                        </dd>
                                    </div>
                                </dl>
                                {chip.placement ? (
                                    <button
                                        type="button"
                                        className="secondary"
                                        onClick={() => setPlacementOpen(true)}
                                    >
                                        Socket placement…
                                    </button>
                                ) : (
                                    <p className="notice">
                                        Socket placement is unverified for this
                                        package.
                                    </p>
                                )}
                            </>
                        ) : (
                            <p className="muted inspector-empty">
                                Select an exact catalog entry to see its memory
                                and package details.
                            </p>
                        )}
                    </aside>
                )}
                {!inspectorOpen && (
                    <button
                        className="expand-inspector"
                        type="button"
                        onClick={() => setInspectorOpen(true)}
                    >
                        <CaretLeft aria-hidden="true" /> Inspector
                    </button>
                )}
            </div>
            <footer className="statusbar">
                <div>
                    <span
                        className={`status-dot ${programmer?.supported ? "connected" : ""}`}
                    />{" "}
                    <strong role="status">{connectionMessage}</strong>
                    {programmer && (
                        <span className="muted">
                            {" "}
                            · {programmer.model} · firmware{" "}
                            {programmer.firmware}
                        </span>
                    )}{" "}
                    <button
                        type="button"
                        className="text-button"
                        disabled={busy}
                        onClick={checkProgrammer}
                    >
                        Check connection
                    </button>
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
                <WorkspaceDialog
                    titleId="placement-title"
                    onClose={() => setPlacementOpen(false)}
                >
                    <div className="dialog-heading">
                        <h2 id="placement-title">T48 socket placement</h2>
                        <button
                            type="button"
                            className="icon-button"
                            onClick={() => setPlacementOpen(false)}
                            aria-label="Close socket placement"
                        >
                            <X size={22} aria-hidden="true" />
                        </button>
                    </div>
                    <p>
                        {chip.name} · DIP-{chip.pinCount}
                    </p>
                    {placementIssue && (
                        <p role="alert" className="notice">
                            {placementIssue.message}
                        </p>
                    )}
                    <SocketDiagram
                        placement={chip.placement}
                        badPins={placementIssue?.badPins ?? []}
                    />
                </WorkspaceDialog>
            )}
            {pickerOpen && (
                <WorkspaceDialog titleId="picker-title" onClose={closePicker}>
                    <div className="dialog-heading">
                        <h2 id="picker-title">Select a chip</h2>
                        <button
                            type="button"
                            className="icon-button"
                            onClick={closePicker}
                            aria-label="Close chip picker"
                        >
                            <X size={22} aria-hidden="true" />
                        </button>
                    </div>
                    <label htmlFor="chip-search">
                        Search by part number or manufacturer
                    </label>
                    <input
                        id="chip-search"
                        type="search"
                        value={query}
                        disabled={loadingChip}
                        onChange={(event) => setQuery(event.target.value)}
                        placeholder="e.g. SST39SF040"
                    />
                    <p className="muted catalog-hint">
                        Select the exact part and package. Showing up to 100
                        matches.
                    </p>
                    <div className="results" aria-live="polite">
                        {loadingChip && (
                            <p className="muted">Loading chip details…</p>
                        )}
                        {catalogMessage && (
                            <p className="muted">{catalogMessage}</p>
                        )}
                        {entries.map((entry) => (
                            <button
                                type="button"
                                key={`${entry.name}-${entry.manufacturer}`}
                                aria-disabled={loadingChip}
                                onClick={() => {
                                    if (!loadingChip) void selectChip(entry);
                                }}
                            >
                                <strong>{entry.name}</strong>
                                <span>
                                    {entry.manufacturer ||
                                        "Manufacturer unknown"}
                                </span>
                            </button>
                        ))}
                    </div>
                </WorkspaceDialog>
            )}
            {confirmation && chip && (
                <WorkspaceDialog
                    titleId="operation-title"
                    onClose={() => setConfirmation(null)}
                >
                    <div className="dialog-heading">
                        <h2 id="operation-title">
                            {operationLabels[confirmation.operation]}{" "}
                            {chip.name}
                        </h2>
                        <button
                            type="button"
                            className="icon-button"
                            onClick={() => setConfirmation(null)}
                            aria-label="Cancel operation"
                        >
                            <X size={22} aria-hidden="true" />
                        </button>
                    </div>
                    <p>
                        {chip.pinCount}-pin DIP · T48 ZIF · Code memory ·{" "}
                        {size(chip.codeMemoryBytes)}
                    </p>
                    {confirmation.image && (
                        <p>
                            <strong>{confirmation.image.source}</strong> ·{" "}
                            {size(confirmation.image.size)} · CRC-32{" "}
                            {confirmation.image.crc32}
                        </p>
                    )}
                    {confirmation.image &&
                        bufferPadding(confirmation.image, chip) && (
                            <p className="notice">
                                {bufferPadding(confirmation.image, chip)}
                            </p>
                        )}
                    <p className="notice">
                        {confirmation.operation === "program"
                            ? "BurnKit erases the entire chip, programs it from this buffer, and verifies every byte."
                            : "BurnKit erases the entire chip and checks that code memory is blank."}
                    </p>
                    <label className="confirmation">
                        <input
                            type="checkbox"
                            checked={destructiveConfirmed}
                            onChange={(event) =>
                                setDestructiveConfirmed(event.target.checked)
                            }
                        />{" "}
                        I confirm the chip and its placement and understand that
                        its current contents will be erased.
                    </label>
                    <button
                        type="button"
                        className="primary"
                        disabled={
                            !destructiveConfirmed ||
                            operationBlock(
                                confirmation.operation,
                                confirmation.image,
                            ) !== null
                        }
                        onClick={() => {
                            setConfirmation(null);
                            void runOperation(
                                confirmation.operation,
                                confirmation.image,
                                destructiveConfirmed,
                            );
                        }}
                    >
                        {operationLabels[confirmation.operation]} chip
                    </button>
                </WorkspaceDialog>
            )}
            {diagnostics && (
                <WorkspaceDialog
                    titleId="sram-title"
                    onClose={() => {
                        if (!busy) setDiagnostics(false);
                    }}
                >
                    <div className="dialog-heading">
                        <h2 id="sram-title">SRAM test</h2>
                        <button
                            type="button"
                            className="icon-button"
                            disabled={busy}
                            onClick={() => setDiagnostics(false)}
                            aria-label="Close diagnostics"
                        >
                            <X size={22} aria-hidden="true" />
                        </button>
                    </div>
                    <p>Standard SRAM 628512 · 512 KiB · T48 · ZIF socket</p>
                    <p className="notice">
                        This test overwrites the entire SRAM with five patterns.
                        This profile has no automatic pin-contact check. Confirm
                        the chip and its placement before starting.
                    </p>
                    <label className="confirmation">
                        <input
                            type="checkbox"
                            checked={confirmed}
                            disabled={busy}
                            onChange={(event) =>
                                setConfirmed(event.target.checked)
                            }
                        />{" "}
                        I confirm the chip and placement and understand that its
                        contents will be overwritten.
                    </label>
                    <button
                        type="button"
                        className="primary"
                        onClick={testSram}
                        disabled={busy || !confirmed}
                    >
                        {busy ? "Testing…" : "Start SRAM test"}
                    </button>
                    {busy && progress !== null && (
                        <p role="status">
                            <progress max={100} value={progress} /> {progress}%
                        </p>
                    )}
                    {error && <p role="alert">{error}</p>}
                    {report && (
                        <div aria-live="polite">
                            <h3>
                                {passed} / {report.patterns.length} patterns
                                passed
                            </h3>
                            <p>
                                {report.bytes.toLocaleString()} bytes per
                                pattern · T48 firmware {report.firmware}
                            </p>
                            <ul>
                                {report.patterns.map((pattern) => (
                                    <li key={pattern.name}>
                                        <strong>{pattern.name}:</strong>{" "}
                                        {pattern.mismatch
                                            ? `Mismatch at ${hex(pattern.mismatch.address, 6)}; expected ${hex(pattern.mismatch.expected, 2)}, read ${hex(pattern.mismatch.actual, 2)}.`
                                            : "Passed"}
                                    </li>
                                ))}
                            </ul>
                            {passed !== report.patterns.length && (
                                <p>
                                    Check placement and contacts; a mismatch
                                    alone does not identify the cause.
                                </p>
                            )}
                        </div>
                    )}
                </WorkspaceDialog>
            )}
        </main>
    );
}
export default App;
