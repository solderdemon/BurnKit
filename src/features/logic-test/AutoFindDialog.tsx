import { X } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import { useTranslation } from "../../shared/i18n";
import type {
    AutoFindOptions,
    AutoFindReport,
    ChipIdentity,
} from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { chipJobError } from "../chip-jobs/chipJobs";
import {
    autoFindSummary,
    cancelJob,
    loadAutoFindOptions,
    runAutoFind,
} from "./logicTest";
import "./LogicWorkspace.css";

const catalogSupply = "catalog";

/**
 * Auto-find for an unmarked logic IC: choose the pin count and supply,
 * confirm the power warning, run the scan, and pick a matching part.
 */
export default function AutoFindDialog({
    demo,
    blockedReason,
    onClose,
    onRunning,
    onFinished,
    onSelect,
}: {
    demo: boolean;
    /** Why no scan can start now, such as no programmer. */
    blockedReason: string | null;
    onClose: () => void;
    onRunning: () => void;
    /** The activity line and state for a finished or failed scan. */
    onFinished: (
        detail: string,
        state: "success" | "error",
        requiresReconnect: boolean,
    ) => void;
    onSelect: (match: ChipIdentity) => void;
}) {
    const t = useTranslation();
    const [options, setOptions] = useState<AutoFindOptions | null>(null);
    const [error, setError] = useState<string | null>(null);
    const [pins, setPins] = useState(14);
    const [supply, setSupply] = useState(catalogSupply);
    const [confirmed, setConfirmed] = useState(false);
    const [progress, setProgress] = useState<number | null>(null);
    const [running, setRunning] = useState(false);
    const [report, setReport] = useState<AutoFindReport | null>(null);
    const jobId = useRef<string | null>(null);

    useEffect(() => {
        let active = true;
        loadAutoFindOptions(demo)
            .then((loaded) => {
                if (!active) return;
                setOptions(loaded);
                if (!loaded.pinCounts.some((option) => option.pins === 14))
                    setPins(loaded.pinCounts[0]?.pins ?? 0);
            })
            .catch((reason) => active && setError(String(reason)));
        return () => {
            active = false;
        };
    }, [demo]);

    const option = options?.pinCounts.find((entry) => entry.pins === pins);
    const catalogVoltage = option?.catalogSupplies.join(", ") ?? "?";
    const supplyText =
        supply === catalogSupply
            ? t("logic.catalogVoltageInline", { supply: catalogVoltage })
            : t("logic.voltsInline", { supply });
    const layouts = (option?.powerLayouts ?? [])
        .map((layout) =>
            t("logic.powerLayout", {
                supply: layout.supplyPins.join("+") || "—",
                ground: layout.groundPins.join("+") || "—",
                count: layout.candidates,
            }),
        )
        .join("; ");
    const reason = options?.reason ?? blockedReason;

    async function start() {
        if (!option || !confirmed || running || reason) return;
        setRunning(true);
        setReport(null);
        setError(null);
        setProgress(0);
        onRunning();
        try {
            const result = await runAutoFind(
                demo,
                {
                    pinCount: pins,
                    supply: supply === catalogSupply ? null : supply,
                    confirmed,
                },
                ({ bytesDone, bytesTotal }) =>
                    setProgress(
                        bytesDone !== null && bytesTotal
                            ? Math.floor((bytesDone * 100) / bytesTotal)
                            : null,
                    ),
                (id) => {
                    jobId.current = id;
                },
            );
            if (result.kind === "logicAutoFind") {
                setReport(result);
                onFinished(autoFindSummary(result, t), "success", false);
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
            jobId.current = null;
            setRunning(false);
            setProgress(null);
        }
    }

    return (
        <WorkspaceDialog
            titleId="auto-find-title"
            onClose={() => {
                if (!running) onClose();
            }}
        >
            <div className="dialog-heading">
                <h2 id="auto-find-title">{t("logic.autoFindTitle")}</h2>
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
            <p>{t("logic.autoFindExplanation")}</p>
            {options && options.pinCounts.length > 0 && (
                <fieldset className="auto-find-fields" disabled={running}>
                    <label htmlFor="auto-find-pins">
                        {t("logic.pinCount")}
                    </label>
                    <select
                        id="auto-find-pins"
                        value={pins}
                        onChange={(event) => {
                            setPins(Number(event.target.value));
                            setConfirmed(false);
                            setReport(null);
                        }}
                    >
                        {options.pinCounts.map((entry) => (
                            <option key={entry.pins} value={entry.pins}>
                                {t("logic.pinCountOption", {
                                    pins: entry.pins,
                                    count: entry.candidates,
                                })}
                            </option>
                        ))}
                    </select>
                    <label htmlFor="auto-find-supply">
                        {t("logic.supply")}
                    </label>
                    <select
                        id="auto-find-supply"
                        value={supply}
                        onChange={(event) => {
                            setSupply(event.target.value);
                            setConfirmed(false);
                        }}
                    >
                        <option value={catalogSupply}>
                            {t("logic.catalogVoltage", {
                                supply: catalogVoltage,
                            })}
                        </option>
                        {options.supplies.map((value) => (
                            <option key={value} value={value}>
                                {t("logic.volts", { supply: value })}
                            </option>
                        ))}
                    </select>
                </fieldset>
            )}
            {option && (
                <div role="alert" className="notice auto-find-warning">
                    <p>
                        {t("logic.autoFindWarning", {
                            pins,
                            count: option.candidates,
                            layouts,
                        })}
                    </p>
                    <p>{t("logic.autoFindStress")}</p>
                </div>
            )}
            {option && (
                <label className="auto-find-confirm">
                    <input
                        type="checkbox"
                        checked={confirmed}
                        disabled={running}
                        onChange={(event) => setConfirmed(event.target.checked)}
                    />
                    {t("logic.autoFindConfirm", { supply: supplyText })}
                </label>
            )}
            {running && (
                <div className="auto-find-progress">
                    <progress
                        aria-label={t("logic.autoFindProgress")}
                        max={100}
                        value={progress ?? undefined}
                    />
                    {progress !== null && <span>{progress}%</span>}
                </div>
            )}
            {(error || (reason && !running)) && (
                <p className="sram-error" role="alert">
                    {t(error ?? reason ?? "")}
                </p>
            )}
            {report && (
                <div aria-live="polite">
                    <p>{autoFindSummary(report, t)}</p>
                    {report.matches.length > 0 && (
                        <ul className="auto-find-matches">
                            {report.matches.map((match) => (
                                <li key={match.name}>
                                    <span className="selectable">
                                        {match.name}
                                    </span>
                                    <button
                                        type="button"
                                        className="secondary"
                                        onClick={() => onSelect(match)}
                                    >
                                        {t("logic.selectMatch")}
                                    </button>
                                </li>
                            ))}
                        </ul>
                    )}
                    {report.errors.length > 0 && (
                        <p className="logic-legend">
                            {t("logic.autoFindErrors", {
                                count: report.errors.length,
                                names: report.errors
                                    .map(({ name }) => name)
                                    .join(", "),
                            })}
                        </p>
                    )}
                </div>
            )}
            <div className="auto-find-actions">
                {running ? (
                    <button
                        type="button"
                        className="secondary"
                        onClick={() => {
                            if (jobId.current)
                                void cancelJob(demo, jobId.current);
                        }}
                    >
                        {t("logic.stopScan")}
                    </button>
                ) : (
                    <button
                        type="button"
                        className="secondary"
                        onClick={onClose}
                    >
                        {t("operations.close")}
                    </button>
                )}
                <button
                    type="button"
                    className="primary"
                    disabled={!option || !confirmed || running || !!reason}
                    onClick={() => void start()}
                >
                    {running ? t("logic.scanning") : t("logic.startScan")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}
