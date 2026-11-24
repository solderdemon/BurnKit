import {
    CaretDown,
    CaretLeft,
    CaretRight,
    CaretUp,
    GridFour,
    X,
} from "@phosphor-icons/react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { type ReactNode, useEffect, useRef, useState } from "react";
import type {
    CatalogEntry,
    ChipDetail,
    ProgrammerStatus,
    SramReport,
} from "./contracts";
import "./App.css";

const demo = new URLSearchParams(window.location.search).get("demo") === "1";
const demoEntries: CatalogEntry[] = [
    { name: "SST39SF040 (DIP32)", manufacturer: "Microchip" },
    { name: "W25Q64FV (DIP8)", manufacturer: "Winbond" },
    { name: "AT28C256 (DIP28)", manufacturer: "Microchip" },
];
const unavailable = {
    available: false,
    reason: "Chip operations are not implemented yet.",
};
const demoChip = (entry: CatalogEntry): ChipDetail => ({
    ...entry,
    codeMemoryBytes: entry.name.startsWith("W25")
        ? 8388608
        : entry.name.startsWith("AT")
          ? 32768
          : 524288,
    pinCount: entry.name.startsWith("W25")
        ? 8
        : entry.name.startsWith("AT")
          ? 28
          : 32,
    adapterCode: 0,
    expectedId: entry.name.startsWith("SST") ? 0xbfb7 : null,
    capabilities: {
        read: unavailable,
        program: unavailable,
        erase: unavailable,
        verify: unavailable,
    },
});
const hex = (value: number, width: number) =>
    `0x${value.toString(16).toUpperCase().padStart(width, "0")}`;
const size = (bytes: number) =>
    bytes >= 1048576
        ? `${bytes / 1048576} MiB`
        : bytes >= 1024
          ? `${bytes / 1024} KiB`
          : `${bytes} bytes`;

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
                if (!diagnostics) setPickerOpen(true);
            }
        }
        window.addEventListener("keydown", shortcuts);
        return () => window.removeEventListener("keydown", shortcuts);
    }, [diagnostics]);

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
    const operations = [
        ["Read", chip?.capabilities.read.reason],
        ["Verify", chip?.capabilities.verify.reason],
        ["Program", chip?.capabilities.program.reason],
    ];
    const passed =
        report?.patterns.filter((pattern) => !pattern.mismatch).length ?? 0;
    return (
        <main className="app">
            <header className="topbar">
                <div className="brand">
                    <span className="brand-mark">B</span>
                    <span>BurnKit</span>
                    {demo && <span className="demo">Demo</span>}
                </div>
                <div
                    className="toolbar"
                    role="toolbar"
                    aria-label="Chip operations"
                >
                    <button
                        className="chip-button"
                        type="button"
                        onClick={() => setPickerOpen(true)}
                        aria-haspopup="dialog"
                    >
                        <span className="muted">CHIP</span>{" "}
                        {chip?.name ?? "Select a chip…"}{" "}
                        <CaretDown aria-hidden="true" />
                    </button>
                    <div className="toolbar-group">
                        {operations.map(([action, capabilityReason]) => {
                            const reason =
                                blockedReason ??
                                capabilityReason ??
                                unavailable.reason;
                            return (
                                <span key={action} title={reason}>
                                    <button
                                        type="button"
                                        disabled
                                        aria-label={`${action}: ${reason}`}
                                    >
                                        {action}
                                    </button>
                                </span>
                            );
                        })}
                    </div>
                    <details className="menu">
                        <summary aria-label="More operations">•••</summary>
                        <div className="menu-popover">
                            <p className="menu-label">OPERATIONS</p>
                            {["Read ID", "Blank Check", "Erase"].map(
                                (action) => {
                                    const reason =
                                        blockedReason ??
                                        (action === "Erase"
                                            ? chip?.capabilities.erase.reason
                                            : null) ??
                                        unavailable.reason;
                                    return (
                                        <span key={action} title={reason}>
                                            <button
                                                type="button"
                                                disabled
                                                aria-label={`${action}: ${reason}`}
                                            >
                                                {action}
                                            </button>
                                        </span>
                                    );
                                },
                            )}
                            <hr />
                            <button
                                type="button"
                                onClick={() => setDiagnostics(true)}
                            >
                                Diagnostics · SRAM test
                            </button>
                        </div>
                    </details>
                </div>
            </header>
            {demo && (
                <div className="demo-controls">
                    <span>Demo scenarios:</span>
                    <button
                        type="button"
                        onClick={() => {
                            setProgrammer(null);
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
                        onClick={() => {
                            setBusy(false);
                            setProgrammer(null);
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
                </div>
            )}
            <div className="workspace">
                <section className="buffer" aria-labelledby="buffer-title">
                    <div className="section-bar">
                        <div>
                            <span className="eyebrow">BUFFER</span>
                            <h1 id="buffer-title">Memory workspace</h1>
                        </div>
                        <span className="pill">No image loaded</span>
                    </div>
                    <div className="buffer-meta">
                        <span>
                            Source <strong>—</strong>
                        </span>
                        <span>
                            Size <strong>—</strong>
                        </span>
                        <span>
                            Region <strong>—</strong>
                        </span>
                    </div>
                    <div className="empty-state">
                        <div className="empty-icon" aria-hidden="true">
                            <GridFour size={26} />
                        </div>
                        <h2>Your buffer will appear here</h2>
                        <p>
                            Select a chip to inspect its details. Image files
                            and chip reads will be available in a future update.
                        </p>
                        <button
                            type="button"
                            className="secondary"
                            onClick={() => setPickerOpen(true)}
                        >
                            Select a chip
                        </button>
                    </div>
                </section>
                {inspectorOpen && (
                    <aside
                        className="inspector"
                        aria-labelledby="inspector-title"
                    >
                        <div className="section-bar">
                            <div>
                                <span className="eyebrow">TARGET</span>
                                <h2 id="inspector-title">Chip inspector</h2>
                            </div>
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
                                    <div>
                                        <dt>Adapter code</dt>
                                        <dd>
                                            {chip.adapterCode ||
                                                "Not specified"}
                                        </dd>
                                    </div>
                                </dl>
                                <p className="notice">
                                    Socket placement and adapter requirements
                                    have not been verified. Confirm the exact
                                    package and placement before hardware
                                    operations.
                                </p>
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
            {pickerOpen && (
                <WorkspaceDialog titleId="picker-title" onClose={closePicker}>
                    <div className="dialog-heading">
                        <div>
                            <span className="eyebrow">T48 CATALOG</span>
                            <h2 id="picker-title">Select a chip</h2>
                        </div>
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
            {diagnostics && (
                <WorkspaceDialog
                    titleId="sram-title"
                    onClose={() => {
                        if (!busy) setDiagnostics(false);
                    }}
                >
                    <div className="dialog-heading">
                        <div>
                            <span className="eyebrow">DIAGNOSTICS</span>
                            <h2 id="sram-title">SRAM test</h2>
                        </div>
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
