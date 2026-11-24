import { Channel, invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import type { ProgrammerStatus, SramReport } from "./contracts";
import "./App.css";

function hex(value: number, width: number) {
    return `0x${value.toString(16).toUpperCase().padStart(width, "0")}`;
}

function App() {
    const [status, setStatus] = useState("Check your programmer connection.");
    const [busy, setBusy] = useState(false);
    const [confirmed, setConfirmed] = useState(false);
    const [progress, setProgress] = useState<number | null>(null);
    const [report, setReport] = useState<SramReport | null>(null);
    const [error, setError] = useState<string | null>(null);

    async function checkProgrammer() {
        setProgress(null);
        setBusy(true);
        setStatus("Searching for a programmer…");
        try {
            const programmer =
                await invoke<ProgrammerStatus>("check_programmer");
            setStatus(
                `${programmer.model}, firmware ${programmer.firmware}. ${programmer.supported ? "T48 detected." : "This model is not supported yet."}`,
            );
        } catch (reason) {
            setStatus(`Could not open programmer: ${String(reason)}`);
        } finally {
            setBusy(false);
        }
    }

    async function testSram() {
        setBusy(true);
        setError(null);
        setReport(null);
        setProgress(0);
        const onProgress = new Channel<{ done: number; total: number }>();
        onProgress.onmessage = ({ done, total }) =>
            setProgress(total ? Math.floor((done / total) * 100) : 0);
        try {
            const result = await invoke<SramReport>("test_sram", {
                confirmed,
                onProgress,
            });
            setReport(result);
        } catch (reason) {
            setError(String(reason));
        } finally {
            setBusy(false);
            setConfirmed(false);
        }
    }

    const passed =
        report?.patterns.filter((pattern) => pattern.mismatch === null)
            .length ?? 0;
    return (
        <main className="container">
            <h1>BurnKit</h1>
            <section aria-labelledby="connection-heading">
                <h2 id="connection-heading">Programmer</h2>
                <button type="button" onClick={checkProgrammer} disabled={busy}>
                    Check programmer
                </button>
                <p role="status">{status}</p>
            </section>
            <section aria-labelledby="sram-heading">
                <h2 id="sram-heading">Diagnostics · SRAM test</h2>
                <p>
                    Profile: Standard SRAM 628512 · 512 KiB · T48 · ZIF socket
                </p>
                <p>
                    This test overwrites the entire SRAM with five patterns.
                    This profile has no automatic pin-contact check. Confirm the
                    chip and its placement before starting.
                </p>
                <label>
                    <input
                        type="checkbox"
                        checked={confirmed}
                        disabled={busy}
                        onChange={(event) => setConfirmed(event.target.checked)}
                    />{" "}
                    I confirm the chip and placement and understand that its
                    contents will be overwritten.
                </label>
                <div>
                    <button
                        type="button"
                        onClick={testSram}
                        disabled={busy || !confirmed}
                    >
                        {busy && progress !== null
                            ? "Testing…"
                            : "Start SRAM test"}
                    </button>
                </div>
                {busy && progress !== null && (
                    <p role="status">
                        <progress max={100} value={progress} /> {progress}%
                    </p>
                )}
                {error && <p role="alert">{error}</p>}
                {report && (
                    <div aria-live="polite">
                        <h3>
                            {passed} / {report.patterns.length} patterns passed
                        </h3>
                        <p>
                            {report.bytes.toLocaleString()} bytes per pattern ·
                            T48 firmware {report.firmware}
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
                                Check placement and contacts; a mismatch alone
                                does not identify the cause.
                            </p>
                        )}
                    </div>
                )}
            </section>
        </main>
    );
}
export default App;
