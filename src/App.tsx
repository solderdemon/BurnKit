import {
    CaretDown,
    CaretLeft,
    CaretRight,
    CaretUp,
    Check,
    Cpu,
    MagnifyingGlass,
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

function chipNameParts(fullName: string) {
    const packageStart = fullName.indexOf("@");
    const packageName =
        packageStart < 0 ? "" : fullName.slice(packageStart + 1).trim();
    const name = (
        packageStart < 0 ? fullName : fullName.slice(0, packageStart)
    ).trim();
    const prefix = name.match(/^(?:\([^()]+\)\s*)+/)?.[0] ?? "";
    const suffix =
        name.slice(prefix.length).match(/(?:\s*\([^()]+\))+$/)?.[0] ?? "";
    const partNumber = name
        .slice(prefix.length, name.length - suffix.length)
        .trim();
    if (!partNumber)
        return { partNumber: fullName, packageName: "", variants: [] };
    const variants = [...`${suffix}${prefix}`.matchAll(/\(([^()]+)\)/g)].map(
        ([, variant]) => variant.trim(),
    );
    return { partNumber, packageName, variants };
}

function ChipResultLabel({ entry }: { entry: CatalogEntry }) {
    const { partNumber, packageName, variants } = chipNameParts(entry.name);
    const metadata = [
        entry.manufacturer || "Manufacturer unknown",
        packageName,
        ...variants,
    ]
        .filter(Boolean)
        .join(" · ");

    return (
        <span className="chip-result-label">
            <strong>{partNumber}</strong>
            <span>{metadata}</span>
        </span>
    );
}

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
    className = "dialog",
}: {
    titleId: string;
    onClose: () => void;
    children: ReactNode;
    className?: string;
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
            className={className}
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
    const searchTerm = query.trim().toLowerCase();
    const [catalogAttempt, setCatalogAttempt] = useState(0);
    const [catalog, setCatalog] = useState<{
        query: string;
        attempt: number;
        entries: CatalogEntry[];
        error?: string;
    } | null>(null);
    const catalogPending =
        catalog?.query !== searchTerm || catalog?.attempt !== catalogAttempt;
    const entries = catalog?.entries ?? [];
    const resultsRef = useRef<HTMLDivElement>(null);
    const searchRef = useRef<HTMLInputElement>(null);
    const [selectionError, setSelectionError] = useState("");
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
        let active = true;
        const request = { query: searchTerm, attempt: catalogAttempt };
        const timer = window.setTimeout(
            async () => {
                try {
                    const entries = demo
                        ? demoEntries.filter(({ name, manufacturer }) =>
                              searchTerm
                                  .split(/\s+/)
                                  .every(
                                      (term) =>
                                          name.toLowerCase().includes(term) ||
                                          manufacturer
                                              .toLowerCase()
                                              .includes(term),
                                  ),
                          )
                        : await invoke<CatalogEntry[]>("search_catalog", {
                              query: searchTerm,
                          });
                    if (active) {
                        setCatalog({ ...request, entries });
                    }
                } catch (reason) {
                    if (active) {
                        setCatalog({
                            ...request,
                            entries: [],
                            error: String(reason),
                        });
                    }
                }
            },
            searchTerm ? 120 : 0,
        );
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [searchTerm, catalogAttempt]);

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
        setSelectionError("");
        setPickerOpen(false);
    }

    function changeChipQuery(value: string) {
        setQuery(value);
        setSelectionError("");
        if (resultsRef.current) resultsRef.current.scrollTop = 0;
    }

    async function selectChip(entry: CatalogEntry) {
        const request = ++selection.current;
        setSelectionError("");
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
        } catch (reason) {
            if (request !== selection.current) return;
            setLoadingChip(false);
            setSelectionError(
                `Could not load ${entry.name}. ${String(reason)}`,
            );
            if (resultsRef.current) resultsRef.current.scrollTop = 0;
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
                <WorkspaceDialog
                    titleId="picker-title"
                    onClose={closePicker}
                    className="dialog chip-picker"
                >
                    <div className="chip-picker-header">
                        <div className="chip-picker-heading">
                            <span className="chip-picker-symbol">
                                <Cpu size={22} aria-hidden="true" />
                            </span>
                            <h2 id="picker-title">Select a chip</h2>
                            <button
                                type="button"
                                className="chip-picker-icon-button"
                                onClick={closePicker}
                                aria-label="Close chip picker"
                            >
                                <X size={18} aria-hidden="true" />
                            </button>
                        </div>
                        <div className="chip-search-field">
                            <MagnifyingGlass size={19} aria-hidden="true" />
                            <input
                                ref={searchRef}
                                id="chip-search"
                                type="search"
                                aria-label="Search by part number or manufacturer"
                                placeholder="Search by part number or manufacturer"
                                value={query}
                                readOnly={loadingChip}
                                onChange={(event) =>
                                    changeChipQuery(event.target.value)
                                }
                                onKeyDown={(event) => {
                                    if (
                                        event.key === "ArrowDown" &&
                                        !catalogPending &&
                                        !loadingChip
                                    ) {
                                        const first =
                                            resultsRef.current?.querySelector<HTMLButtonElement>(
                                                ".chip-result",
                                            );
                                        if (!first) return;
                                        event.preventDefault();
                                        first.focus();
                                    }
                                }}
                            />
                            {query && !loadingChip && (
                                <button
                                    type="button"
                                    className="chip-picker-icon-button"
                                    aria-label="Clear search"
                                    onClick={() => {
                                        changeChipQuery("");
                                        searchRef.current?.focus();
                                    }}
                                >
                                    <X size={15} aria-hidden="true" />
                                </button>
                            )}
                        </div>
                    </div>
                    <div
                        className="chip-results"
                        ref={resultsRef}
                        aria-busy={catalogPending}
                    >
                        {selectionError && (
                            <p className="chip-picker-error" role="alert">
                                {selectionError}
                            </p>
                        )}
                        {!entries.length && (
                            <div className="chip-picker-state">
                                <div>
                                    <strong>
                                        {catalogPending
                                            ? "Loading catalog…"
                                            : catalog?.error
                                              ? "Catalog unavailable"
                                              : "No matching chips"}
                                    </strong>
                                    {!catalogPending &&
                                        (catalog?.error ? (
                                            <>
                                                <p>{catalog.error}</p>
                                                <button
                                                    type="button"
                                                    className="secondary"
                                                    onClick={() => {
                                                        searchRef.current?.focus();
                                                        setCatalogAttempt(
                                                            (attempt) =>
                                                                attempt + 1,
                                                        );
                                                    }}
                                                >
                                                    Retry
                                                </button>
                                            </>
                                        ) : (
                                            <p>
                                                Try a shorter part number or a
                                                manufacturer name.
                                            </p>
                                        ))}
                                </div>
                            </div>
                        )}
                        {entries.map((entry) => (
                            <button
                                type="button"
                                className="chip-result"
                                key={entry.name}
                                aria-current={
                                    entry.name === chip?.name || undefined
                                }
                                aria-disabled={catalogPending || loadingChip}
                                tabIndex={catalogPending ? -1 : undefined}
                                onClick={() => {
                                    if (!catalogPending && !loadingChip)
                                        void selectChip(entry);
                                }}
                                onKeyDown={(event) => {
                                    if (catalogPending || loadingChip) return;
                                    if (event.key === "ArrowDown") {
                                        event.preventDefault();
                                        const next =
                                            event.currentTarget
                                                .nextElementSibling;
                                        if (next instanceof HTMLButtonElement)
                                            next.focus();
                                    } else if (event.key === "ArrowUp") {
                                        event.preventDefault();
                                        const previous =
                                            event.currentTarget
                                                .previousElementSibling;
                                        if (
                                            previous instanceof
                                            HTMLButtonElement
                                        )
                                            previous.focus();
                                        else searchRef.current?.focus();
                                    }
                                }}
                            >
                                <ChipResultLabel entry={entry} />
                                {entry.name === chip?.name ? (
                                    <Check
                                        size={16}
                                        weight="bold"
                                        aria-hidden="true"
                                    />
                                ) : (
                                    <CaretRight size={15} aria-hidden="true" />
                                )}
                            </button>
                        ))}
                    </div>
                    <footer className="chip-picker-footer">
                        <span role="status">
                            {loadingChip
                                ? "Loading chip details…"
                                : catalogPending
                                  ? "Searching catalog…"
                                  : !catalog?.error &&
                                    `${entries.length} ${entries.length === 1 ? "match" : "matches"}${entries.length === 100 ? " shown" : ""}`}
                        </span>
                        <span>
                            <kbd>Esc</kbd> to close
                        </span>
                    </footer>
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
