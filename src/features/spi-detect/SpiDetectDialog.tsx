import { X } from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import type {
    ChipIdentity,
    SpiDetectOptions,
    SpiDetectReport,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import Select from "../../shared/Select";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { chipJobError } from "../chip-jobs/chipJobs";
import SocketDiagram from "../chips/SocketDiagram";
import {
    jedecHex,
    loadSpiDetectOptions,
    runSpiDetect,
    spiDetectSummary,
} from "./spiDetect";
import "./spiDetect.css";

/**
 * SPI autodetect: choose the package, confirm the chip is SPI flash, read
 * its JEDEC ID, and pick a catalog part with that ID.
 */
export default function SpiDetectDialog({
    demo,
    blockedReason,
    onClose,
    onRunning,
    onFinished,
    onSelect,
}: {
    demo: boolean;
    /** Why no autodetect can start now, such as no programmer. */
    blockedReason: string | null;
    onClose: () => void;
    onRunning: () => void;
    onFinished: (
        detail: string,
        state: "success" | "error",
        requiresReconnect: boolean,
    ) => void;
    onSelect: (match: ChipIdentity) => void;
}) {
    const t = useTranslation();
    const [options, setOptions] = useState<SpiDetectOptions | null>(null);
    const [pins, setPins] = useState(8);
    const [confirmed, setConfirmed] = useState(false);
    const [running, setRunning] = useState(false);
    const [report, setReport] = useState<SpiDetectReport | null>(null);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        let active = true;
        loadSpiDetectOptions(demo)
            .then((loaded) => active && setOptions(loaded))
            .catch((reason) => active && setError(String(reason)));
        return () => {
            active = false;
        };
    }, [demo]);

    const reason = options?.reason ?? blockedReason;

    async function start() {
        if (!confirmed || running || reason) return;
        setRunning(true);
        setReport(null);
        setError(null);
        onRunning();
        try {
            const result = await runSpiDetect(
                demo,
                { pins, confirmed },
                () => {},
            );
            if (result.kind === "spiDetect") {
                setReport(result);
                onFinished(
                    spiDetectSummary(result, t),
                    result.responded ? "success" : "error",
                    false,
                );
            } else if (result.kind === "operationError") {
                setError(result.message);
                onFinished(
                    t(result.message),
                    "error",
                    result.requiresReconnect,
                );
            }
        } catch (rejection) {
            const message = chipJobError(rejection);
            setError(message);
            onFinished(t(message), "error", false);
        } finally {
            setRunning(false);
        }
    }

    return (
        <WorkspaceDialog
            titleId="spi-detect-title"
            onClose={() => {
                if (!running) onClose();
            }}
        >
            <div className="dialog-heading">
                <h2 id="spi-detect-title">{t("spiDetect.title")}</h2>
                <button
                    type="button"
                    className="icon-button"
                    disabled={running}
                    onClick={onClose}
                    aria-label={t("operations.close")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            {options && (
                <>
                    <fieldset className="spi-detect-fields" disabled={running}>
                        <label htmlFor="spi-detect-package">
                            {t("spiDetect.package")}
                        </label>
                        <Select
                            id="spi-detect-package"
                            value={String(pins)}
                            onChange={(value) => {
                                setPins(Number(value));
                                setReport(null);
                            }}
                            options={options.pinCounts.map((count) => ({
                                value: String(count),
                                label: t(
                                    count === 8
                                        ? "spiDetect.package8"
                                        : "spiDetect.package16",
                                ),
                            }))}
                        />
                    </fieldset>
                    {pins === 8 && (
                        <SocketDiagram
                            placement={options.placement}
                            badPins={[]}
                            compact
                            label="SPI"
                        />
                    )}
                    <label className="spi-detect-confirm">
                        <input
                            type="checkbox"
                            checked={confirmed}
                            disabled={running}
                            onChange={(event) =>
                                setConfirmed(event.target.checked)
                            }
                        />
                        {t("spiDetect.confirm")}
                    </label>
                </>
            )}
            {(error || (reason && !running)) && (
                <p
                    className={
                        error ? "spi-detect-error" : "spi-detect-blocked"
                    }
                    role={error ? "alert" : "status"}
                >
                    {t(error ?? reason ?? "")}
                </p>
            )}
            {report && (
                <div aria-live="polite">
                    <dl className="spi-detect-id">
                        <dt>{t("spiDetect.jedecId")}</dt>
                        <dd className="selectable">
                            {jedecHex(report.jedecId)}
                        </dd>
                    </dl>
                    {report.matches.length === 0 && (
                        <p>{spiDetectSummary(report, t)}</p>
                    )}
                    {report.matches.length > 0 && (
                        <ul className="spi-detect-matches">
                            {report.matches.map((match) => (
                                <li key={match.name}>
                                    <span className="selectable">
                                        {match.name}
                                    </span>
                                    <span className="spi-detect-maker">
                                        {match.manufacturer}
                                    </span>
                                    <button
                                        type="button"
                                        className="secondary"
                                        onClick={() => onSelect(match)}
                                    >
                                        {t("spiDetect.select")}
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                </div>
            )}
            <div className="spi-detect-actions">
                <button
                    type="button"
                    className="secondary"
                    disabled={running}
                    onClick={onClose}
                >
                    {t("operations.close")}
                </button>
                <button
                    type="button"
                    className="primary"
                    disabled={!options || !confirmed || running || !!reason}
                    onClick={() => void start()}
                >
                    {running ? t("spiDetect.reading") : t("spiDetect.start")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}
