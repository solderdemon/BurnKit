import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { BufferMetadata, ChipDetail } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import SocketDiagram from "../chips/SocketDiagram";
import { useProgramSound } from "./useProgramSound";
import "./ProgramDialog.css";

export default function ProgramDialog({
    chip,
    image,
    running,
    log,
    state,
    demo,
    progress,
    badPins = [],
    count,
    onClose,
    onNext,
    nextBlocked,
}: {
    chip: ChipDetail;
    image: BufferMetadata;
    running: boolean;
    log: string[];
    state?: "running" | "success" | "error";
    demo: boolean;
    progress: number | null;
    badPins?: number[];
    count: number;
    onClose: () => void;
    onNext: () => void;
    nextBlocked: string | null;
}) {
    const { enabled, setEnabled, prepareSound } = useProgramSound(state);
    const [saving, setSaving] = useState(false);
    const [saveMessage, setSaveMessage] = useState("");
    const programButton = useRef<HTMLButtonElement>(null);
    const status = running
        ? "Programming…"
        : state === "success"
          ? "Verified"
          : state === "error"
            ? "Programming failed"
            : "Ready";
    const actionLabel =
        state === "success"
            ? "Program next"
            : state === "error"
              ? "Retry"
              : "Program";

    useEffect(() => {
        const button = programButton.current;
        button?.focus();

        function handleSpace(event: KeyboardEvent) {
            if (
                event.key !== " " ||
                event.defaultPrevented ||
                event.altKey ||
                event.ctrlKey ||
                event.metaKey ||
                event.shiftKey
            ) {
                return;
            }
            if (
                event.target instanceof Element &&
                event.target !== button &&
                event.target.closest("button, input, summary")
            ) {
                return;
            }
            event.preventDefault();
            if (!event.repeat) button?.click();
        }

        window.addEventListener("keydown", handleSpace);
        return () => window.removeEventListener("keydown", handleSpace);
    }, []);

    async function saveLog() {
        const contents = [
            chip.name,
            `${image.source} · CRC-32 ${image.crc32}`,
            status,
            "",
            ...log,
            "",
        ].join("\n");
        setSaving(true);
        setSaveMessage("");
        try {
            if (demo) {
                const url = URL.createObjectURL(
                    new Blob([contents], { type: "text/plain" }),
                );
                const link = document.createElement("a");
                link.href = url;
                link.download = "burnkit-program.log";
                link.click();
                window.setTimeout(() => URL.revokeObjectURL(url), 1000);
            } else {
                const saved = await invoke<boolean>("save_program_log", {
                    contents,
                });
                if (saved) setSaveMessage("Log saved.");
            }
        } catch (error) {
            setSaveMessage(`Could not save log. ${String(error)}`);
        } finally {
            setSaving(false);
        }
    }

    return (
        <WorkspaceDialog
            titleId="program-title"
            className="dialog program-dialog"
            onClose={() => !running && !saving && onClose()}
        >
            <div className="program-body">
                <div className="program-main">
                    <header className="program-heading">
                        <h2 id="program-title">{chip.name}</h2>
                        <p title={image.source}>{image.source}</p>
                    </header>
                    <div
                        className="program-status"
                        role="status"
                        data-result={state}
                    >
                        <strong>{status}</strong>
                        {!running && nextBlocked && <span>{nextBlocked}</span>}
                    </div>
                    {chip.name === "ATF22V10C" &&
                        image.region === "fuses" &&
                        image.size === 5892 && (
                            <p className="notice">
                                Use ATF22V10C(UES) to preserve the 64 signature
                                fuses. This mode clears them.
                            </p>
                        )}
                    {chip.fuseCount !== null && (
                        <p className="notice">Experimental T48 PLD support.</p>
                    )}
                    {running && (
                        <progress
                            className="program-progress"
                            aria-label="Current stage progress"
                            max={100}
                            value={progress ?? undefined}
                        />
                    )}
                    {!running && log.length > 0 && (
                        <details className="program-details">
                            <summary>Log</summary>
                            <pre className="program-log selectable">
                                {log.join("\n")}
                            </pre>
                            <button
                                type="button"
                                className="text-button"
                                disabled={saving}
                                onClick={() => void saveLog()}
                            >
                                Save log…
                            </button>
                            {saveMessage && (
                                <span role="status">{saveMessage}</span>
                            )}
                        </details>
                    )}
                </div>

                <aside
                    className="program-side"
                    aria-label="Socket and batch counter"
                >
                    {chip.placement && (
                        <SocketDiagram
                            placement={chip.placement}
                            badPins={badPins}
                            compact
                        />
                    )}
                    <div className="program-counter">
                        <span>Chips verified</span>
                        <strong>{count.toLocaleString()}</strong>
                    </div>
                </aside>
            </div>

            <footer className="program-footer">
                <span>
                    {running
                        ? "Keep the chip in the socket."
                        : "Programming erases the chip."}
                </span>
                <label className="program-beep">
                    <input
                        type="checkbox"
                        checked={enabled}
                        disabled={running}
                        onChange={(event) => setEnabled(event.target.checked)}
                    />
                    Beep
                </label>
                <div className="program-actions">
                    <button
                        type="button"
                        className="secondary"
                        disabled={running || saving}
                        onClick={onClose}
                    >
                        Close
                    </button>
                    <button
                        ref={programButton}
                        type="button"
                        className="primary"
                        aria-label={actionLabel}
                        aria-keyshortcuts="Space"
                        disabled={running || saving || nextBlocked !== null}
                        onClick={() => {
                            setSaveMessage("");
                            prepareSound();
                            onNext();
                        }}
                    >
                        {actionLabel} <kbd>Space</kbd>
                    </button>
                </div>
            </footer>
        </WorkspaceDialog>
    );
}
