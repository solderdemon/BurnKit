import { useTranslation } from "../../shared/i18n";
import { useEffect, useRef, useState } from "react";
import type { BufferMetadata, ChipDetail } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import AdapterNotice from "../chips/AdapterNotice";
import SocketDiagram from "../chips/SocketDiagram";
import { bufferPadding } from "./chipJobs";
import { saveProgramLog } from "./programLogClient";
import type { ProgramCheck, ProgramCheckResult } from "./useChipJobWorkflow";
import { useProgramSound } from "./useProgramSound";
import "./ProgramDialog.css";

const programChecks = [
    { operation: "checkContacts", label: "operations.checkContacts" },
    { operation: "readId", label: "operations.readId" },
    { operation: "blankCheck", label: "operations.blankCheck" },
] as const;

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
    onCheck,
    checkBlocked,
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
    onCheck: (
        operation: ProgramCheck,
    ) => Promise<ProgramCheckResult | undefined>;
    checkBlocked: (operation: ProgramCheck) => string | null;
}) {
    const t = useTranslation();
    const [checking, setChecking] = useState(false);
    const [checkResult, setCheckResult] = useState<ProgramCheckResult>();
    const { enabled, setEnabled, prepareSound } = useProgramSound(state);
    const [saving, setSaving] = useState(false);
    const locked = running || checking || saving;
    const [saveMessage, setSaveMessage] = useState("");
    const programButton = useRef<HTMLButtonElement>(null);
    const fuseNotice =
        image.region === "fuses" ? bufferPadding(image, chip, t) : null;
    const status =
        running || checking
            ? t(
                  checking
                      ? "operations.checkingProgrammerAndChip"
                      : "operations.programming",
              )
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

    async function runCheck(operation: ProgramCheck) {
        setChecking(true);
        setCheckResult(undefined);
        try {
            setCheckResult(await onCheck(operation));
        } finally {
            setChecking(false);
        }
    }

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
            onClose={() => !locked && onClose()}
        >
            <div className="program-body">
                <div className="program-main">
                    <header className="program-heading">
                        <div className="program-title-row">
                            <h2 id="program-title">{chip.name}</h2>
                        </div>
                        <p title={image.source}>{image.source}</p>
                    </header>
                    <div
                        className="program-status"
                        role="status"
                        data-result={checking ? undefined : state}
                    >
                        <strong>{status}</strong>
                        {!running && nextBlocked && <span>{nextBlocked}</span>}
                    </div>
                    {fuseNotice && <p className="notice">{fuseNotice}</p>}
                    <fieldset className="program-checks" disabled={locked}>
                        <legend>{t("operations.preflightChecks")}</legend>
                        <div className="program-check-actions">
                            {programChecks.map(({ operation, label }) => {
                                const blocked = checkBlocked(operation);
                                return (
                                    <button
                                        key={operation}
                                        type="button"
                                        className="secondary"
                                        disabled={blocked !== null}
                                        title={blocked ?? undefined}
                                        onClick={() => void runCheck(operation)}
                                    >
                                        {t(label)}
                                    </button>
                                );
                            })}
                        </div>
                    </fieldset>
                    {checkResult && (
                        <p
                            className="program-check-result"
                            role="status"
                            data-result={checkResult.state}
                        >
                            {checkResult.detail}
                        </p>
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
                        chip.adapter && (
                            <AdapterNotice adapter={chip.adapter} compact />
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
                        disabled={locked}
                        onChange={(event) => setEnabled(event.target.checked)}
                    />
                    {t("operations.beep")}
                </label>
                <div className="program-actions">
                    <button
                        type="button"
                        className="secondary"
                        disabled={locked}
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
                        disabled={locked || nextBlocked !== null}
                        onClick={() => {
                            setSaveMessage("");
                            setCheckResult(undefined);
                            prepareSound();
                            onNext();
                        }}
                    >
                        {actionLabel}
                        <kbd>{t("app.spaceKey")}</kbd>
                    </button>
                </div>
            </footer>
        </WorkspaceDialog>
    );
}
