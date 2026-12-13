import { useEffect, useRef, useState } from "react";
import type {
    BufferMetadata,
    ChipDetail,
    ProgramOptions,
    SerialPatch,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import { useSpaceButton } from "../../shared/useSpaceButton";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import AdapterNotice from "../chips/AdapterNotice";
import IcspWiring from "../chips/IcspWiring";
import { chipNameParts } from "../chips/chipNames";
import SocketDiagram from "../chips/SocketDiagram";
import {
    type ProgramCount,
    serialLabel,
    serialProblem,
    useSerialNumber,
} from "./batch";
import { bufferPadding } from "./chipJobs";
import ProgramLog from "./ProgramLog";
import SerialFields from "./SerialFields";
import { useAutoStart } from "./useAutoStart";
import { programOptions, useProgramOptions } from "./programOptions";
import { useProgramSound } from "./useProgramSound";
import "./ProgramDialog.css";

export default function ProgramDialog({
    chip,
    overIcsp,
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
    /** The chip is programmed on its board over ICSP. */
    overIcsp: boolean;
    image: BufferMetadata;
    running: boolean;
    log: string[];
    state?: "running" | "success" | "error";
    demo: boolean;
    progress: number | null;
    badPins?: number[];
    count: ProgramCount;
    onClose: () => void;
    onNext: (options: ProgramOptions, serial: SerialPatch | null) => void;
    nextBlocked: string | null;
}) {
    const t = useTranslation();
    const { enabled, setEnabled, prepareSound } = useProgramSound(state);
    const { options, shown, isFixed, setOption } = useProgramOptions(
        chip,
        image.region,
        overIcsp,
    );
    // The options may change after a run; its status may not.
    const [verified, setVerified] = useState(true);
    const [saving, setSaving] = useState(false);
    const locked = running || saving;
    const programButton = useSpaceButton();
    // A fuse map has no room for a serial number.
    const serials = image.region !== "fuses";
    const serial = useSerialNumber();
    const serialBlock =
        serials && serial.settings.enabled
            ? serialProblem(serial.settings, image.size)
            : null;
    // Each chip that passes takes the next serial number.
    const passed = useRef(count.passed);
    const { advance } = serial;
    const serialEnabled = serial.settings.enabled;
    // The ref, not the dependencies, makes it one serial per chip.
    useEffect(() => {
        if (count.passed > passed.current && serialEnabled) advance();
        passed.current = count.passed;
    }, [count.passed, serialEnabled, advance]);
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
    const startBlocked = locked || nextBlocked !== null || serialBlock !== null;
    function start() {
        setVerified(options.verify);
        prepareSound();
        onNext(options, serials ? serial.patch() : null);
    }
    // Auto-start needs the contact check, which only the desktop app runs.
    const autoStartOffered =
        !demo && chip.capabilities.checkContacts?.available === true;
    const [autoStartOn, setAutoStartOn] = useState(false);
    const autoStart = useAutoStart({
        enabled: autoStartOffered && autoStartOn,
        chipName: chip.name,
        running,
        canStart: !startBlocked,
        onInsert: start,
    });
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
                    {serials && (
                        <SerialFields
                            settings={serial.settings}
                            onChange={serial.update}
                        />
                    )}
                    {autoStartOffered && (
                        <label className="program-auto-start">
                            <input
                                type="checkbox"
                                checked={autoStartOn}
                                onChange={(event) =>
                                    setAutoStartOn(event.target.checked)
                                }
                            />
                            {t("operations.autoStart")}
                        </label>
                    )}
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
                        serials && serial.settings.enabled
                            ? t("operations.serialAt", {
                                  serial: serialLabel(serial.settings),
                                  address: `0x${serial.settings.address.toString(16).toUpperCase()}`,
                              })
                            : "",
                        status ?? "",
                    ]}
                    saveTitle={t("app.saveLogTitle")}
                    fileType={t("app.programmingLog")}
                    onSaving={setSaving}
                />
                <aside className="program-side">
                    {overIcsp && chip.icsp ? (
                        <IcspWiring guide={chip.icsp} />
                    ) : chip.placement ? (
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
                    {!running && (nextBlocked || serialBlock) && (
                        <span>{nextBlocked ?? t(serialBlock ?? "")}</span>
                    )}
                    <span>
                        {t("operations.programCount", {
                            count: count.passed.toLocaleString(),
                        })}
                        {count.failed > 0 && (
                            <span className="program-failed">
                                {t("operations.programFailedCount", {
                                    count: count.failed.toLocaleString(),
                                })}
                            </span>
                        )}
                    </span>
                    {autoStartOn && autoStartOffered && !running && (
                        <span
                            className={
                                autoStart.error ? "program-failed" : undefined
                            }
                        >
                            {autoStart.error
                                ? t(autoStart.error)
                                : t(
                                      autoStart.phase === "remove"
                                          ? "operations.autoStartRemove"
                                          : "operations.autoStartInsert",
                                  )}
                        </span>
                    )}
                    {serials &&
                        serial.settings.enabled &&
                        !serialBlock &&
                        !running && (
                            <span>
                                {t("operations.nextSerial", {
                                    serial: serialLabel(serial.settings),
                                })}
                            </span>
                        )}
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
                        disabled={
                            locked ||
                            nextBlocked !== null ||
                            serialBlock !== null
                        }
                        onClick={() => {
                            setVerified(options.verify);
                            prepareSound();
                            onNext(options, serials ? serial.patch() : null);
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
