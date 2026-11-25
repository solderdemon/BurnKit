import { X } from "@phosphor-icons/react";
import type { SramReport } from "../../shared/contracts";
import { hex } from "../../shared/format";
import WorkspaceDialog from "../../shared/WorkspaceDialog";

export default function SramDialog({
    busy,
    confirmed,
    progress,
    error,
    report,
    onClose,
    onConfirmedChange,
    onTest,
}: {
    busy: boolean;
    confirmed: boolean;
    progress: number | null;
    error: string | null;
    report: SramReport | null;
    onClose: () => void;
    onConfirmedChange: (confirmed: boolean) => void;
    onTest: () => void;
}) {
    const passed =
        report?.patterns.filter((pattern) => !pattern.mismatch).length ?? 0;
    return (
        <WorkspaceDialog
            titleId="sram-title"
            onClose={() => {
                if (!busy) onClose();
            }}
        >
            <div className="dialog-heading">
                <h2 id="sram-title">SRAM test</h2>
                <button
                    type="button"
                    className="icon-button"
                    disabled={busy}
                    onClick={() => onClose()}
                    aria-label="Close diagnostics"
                >
                    <X size={22} aria-hidden="true" />
                </button>
            </div>
            <p>Standard SRAM 628512 · 512 KiB · T48 · ZIF socket</p>
            <p className="notice">
                This test overwrites the entire SRAM with five patterns. This
                profile has no automatic pin-contact check. Confirm the chip and
                its placement before starting.
            </p>
            <label className="confirmation">
                <input
                    type="checkbox"
                    checked={confirmed}
                    disabled={busy}
                    onChange={(event) =>
                        onConfirmedChange(event.target.checked)
                    }
                />{" "}
                I confirm the chip and placement and understand that its
                contents will be overwritten.
            </label>
            <button
                type="button"
                className="primary"
                onClick={onTest}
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
                        {passed} / {report.patterns.length} patterns passed
                    </h3>
                    <p>
                        {report.bytes.toLocaleString()} bytes per pattern · T48
                        firmware {report.firmware}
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
                            Check placement and contacts; a mismatch alone does
                            not identify the cause.
                        </p>
                    )}
                </div>
            )}
        </WorkspaceDialog>
    );
}
