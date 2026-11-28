import { useTranslation } from "../../shared/i18n";
import { useEffect, useRef, useState } from "react";
import type { BufferMetadata, ChipDetail } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import AdapterNotice from "../chips/AdapterNotice";
import SocketDiagram from "../chips/SocketDiagram";
import { bufferPadding } from "./chipJobs";
import { saveProgramLog } from "./programLogClient";
import UnvalidatedAcknowledgement from "./UnvalidatedAcknowledgement";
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
    /** Starts Program, with the acknowledgement that the part is unvalidated. */
    onNext: (acknowledged: boolean) => void;
    nextBlocked: string | null;
}) {
    const t = useTranslation();
    const needsAcknowledgement = chip.support.acknowledgeDestructive;
    const [acknowledged, setAcknowledged] = useState(false);
    const { enabled, setEnabled, prepareSound } = useProgramSound(state);
    const [saving, setSaving] = useState(false);
    const [saveMessage, setSaveMessage] = useState("");
    const programButton = useRef<HTMLButtonElement>(null);
    const fuseNotice =
        image.region === "fuses" ? bufferPadding(image, chip, t) : null;
    const status = running
        ? t("operations.programming")
        : state === "success"
          ? t("operations.verified")
          : state === "error"
            ? t("operations.programmingFailed")
            : t("app.ready");
    const actionLabel =
        state === "success"
            ? t("operations.programNext")
            : state === "error"
              ? t("operations.retry")
              : t("operations.program");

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
            const saved = await saveProgramLog(
                demo,
                contents,
                t("app.saveLogTitle"),
                t("app.programmingLog"),
            );
            if (saved) setSaveMessage(t("operations.logSaved"));
        } catch (error) {
            setSaveMessage(
                t("operations.couldNotSaveLog", { error: t(String(error)) }),
            );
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
                    {fuseNotice && <p className="notice">{fuseNotice}</p>}
                    {needsAcknowledgement ? (
                        <UnvalidatedAcknowledgement
                            chip={chip}
                            acknowledged={acknowledged}
                            disabled={running}
                            onChange={setAcknowledged}
                        />
                    ) : (
                        chip.support.tier === "experimental" && (
                            <p className="notice">
                                {t("chips.experimentalNote", {
                                    model: chip.programmerModel,
                                })}
                            </p>
                        )
                    )}
                    {running && (
                        <progress
                            className="program-progress"
                            aria-label={t("operations.currentStageProgress")}
                            max={100}
                            value={progress ?? undefined}
                        />
                    )}
                    {!running && log.length > 0 && (
                        <details className="program-details">
                            <summary>{t("operations.log")}</summary>
                            <pre className="program-log selectable">
                                {log.join("\n")}
                            </pre>
                            <button
                                type="button"
                                className="text-button"
                                disabled={saving}
                                onClick={() => void saveLog()}
                            >
                                {t("operations.saveLog")}
                            </button>
                            {saveMessage && (
                                <span role="status">{saveMessage}</span>
                            )}
                        </details>
                    )}
                </div>

                <aside
                    className="program-side"
                    aria-label={t("operations.socketAndBatchCounter")}
                >
                    {chip.placement ? (
                        <SocketDiagram
                            placement={chip.placement}
                            badPins={badPins}
                            compact
                        />
                    ) : (
                        chip.adapterPackage && (
                            <AdapterNotice name={chip.adapterPackage} />
                        )
                    )}
                    <div className="program-counter">
                        <span>{t("operations.chipsVerified")}</span>
                        <strong>{count.toLocaleString()}</strong>
                    </div>
                </aside>
            </div>

            <footer className="program-footer">
                <span>
                    {running
                        ? t("operations.keepChipInSocket")
                        : t("operations.programmingErasesTheChip")}
                </span>
                <label className="program-beep">
                    <input
                        type="checkbox"
                        checked={enabled}
                        disabled={running}
                        onChange={(event) => setEnabled(event.target.checked)}
                    />
                    {t("operations.beep")}
                </label>
                <div className="program-actions">
                    <button
                        type="button"
                        className="secondary"
                        disabled={running || saving}
                        onClick={onClose}
                    >
                        {t("operations.close")}
                    </button>
                    <button
                        ref={programButton}
                        type="button"
                        className="primary"
                        aria-label={actionLabel}
                        aria-keyshortcuts="Space"
                        disabled={
                            running ||
                            saving ||
                            nextBlocked !== null ||
                            (needsAcknowledgement && !acknowledged)
                        }
                        onClick={() => {
                            setSaveMessage("");
                            prepareSound();
                            onNext(acknowledged);
                        }}
                    >
                        {actionLabel} <kbd>{t("app.spaceKey")}</kbd>
                    </button>
                </div>
            </footer>
        </WorkspaceDialog>
    );
}
