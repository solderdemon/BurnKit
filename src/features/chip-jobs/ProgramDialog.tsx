import { useState } from "react";
import type {
    BufferMetadata,
    ChipDetail,
    ProgramOptions,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import { useSpaceButton } from "../../shared/useSpaceButton";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import AdapterNotice from "../chips/AdapterNotice";
import { chipNameParts } from "../chips/chipNames";
import SocketDiagram from "../chips/SocketDiagram";
import { bufferPadding } from "./chipJobs";
import ProgramLog from "./ProgramLog";
import { programOptions, useProgramOptions } from "./programOptions";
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
    onNext: (options: ProgramOptions) => void;
    nextBlocked: string | null;
}) {
    const t = useTranslation();
    const { enabled, setEnabled, prepareSound } = useProgramSound(state);
    const { options, shown, isFixed, setOption } = useProgramOptions(
        chip,
        image.region,
    );
    // The options may change after a run; its status may not.
    const [verified, setVerified] = useState(true);
    const [saving, setSaving] = useState(false);
    const locked = running || saving;
    const programButton = useSpaceButton();
    const notice =
        image.region === "fuses"
            ? bufferPadding(image, chip, t)
            : chip.erasesWholeChip && options.erase
              ? t("operations.eraseWholeMcu")
              : null;
    const status = running
        ? t("operations.programming")
        : state === "success"
          ? t(
                verified
                    ? "operations.verified"
                    : "operations.programmedNotVerified",
            )
          : state === "error"
            ? t("operations.programmingFailed")
            : null;
    const actionLabel =
        state === "success"
            ? t("operations.programNext")
            : state === "error"
              ? t("operations.retry")
              : t("operations.program");

    return (
        <WorkspaceDialog
            titleId="program-title"
            className="dialog program-dialog"
            onClose={() => !locked && onClose()}
        >
            <header className="program-heading">
                <h2 id="program-title">{chip.name}</h2>
                <p data-tooltip={image.source}>
                    {image.region === "data" && `${t("buffers.eeprom")} · `}
                    {image.source}
                </p>
            </header>
            {notice && <p className="notice">{notice}</p>}
            <div className="program-body">
                <fieldset className="program-options" disabled={locked}>
                    <legend>{t("operations.programOptions")}</legend>
                    {shown.map(({ name, label }) => (
                        <label key={name}>
                            <input
                                type="checkbox"
                                checked={options[name]}
                                disabled={isFixed(name)}
                                onChange={(event) =>
                                    setOption(name, event.target.checked)
                                }
                            />
                            {t(label)}
                        </label>
                    ))}
                    <label className="program-beep">
                        <input
                            type="checkbox"
                            checked={enabled}
                            onChange={(event) =>
                                setEnabled(event.target.checked)
                            }
                        />
                        {t("operations.beep")}
                    </label>
                </fieldset>
                <ProgramLog
                    lines={log}
                    state={state}
                    demo={demo}
                    heading={[
                        chip.name,
                        `${image.source} · CRC-32 ${image.crc32}`,
                        programOptions
                            .filter(({ name }) => options[name])
                            .map(({ label }) => t(label))
                            .join(", "),
                        status ?? "",
                    ]}
                    saveTitle={t("app.saveLogTitle")}
                    fileType={t("app.programmingLog")}
                    onSaving={setSaving}
                />
                <aside className="program-side">
                    {chip.placement ? (
                        <SocketDiagram
                            placement={chip.placement}
                            label={chipNameParts(chip.name).partNumber}
                            badPins={badPins}
                            compact
                        />
                    ) : (
                        chip.adapter && (
                            <AdapterNotice adapter={chip.adapter} compact />
                        )
                    )}
                </aside>
            </div>
            <footer className="program-footer">
                <div className="program-status" role="status">
                    {status && <strong data-result={state}>{status}</strong>}
                    {running && (
                        <progress
                            aria-label={t("operations.currentStageProgress")}
                            max={100}
                            value={progress ?? undefined}
                        />
                    )}
                    {!running && nextBlocked && <span>{nextBlocked}</span>}
                    <span>
                        {t("operations.programCount", {
                            count: count.toLocaleString(),
                        })}
                    </span>
                </div>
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
                            setVerified(options.verify);
                            prepareSound();
                            onNext(options);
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
