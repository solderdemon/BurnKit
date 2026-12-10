import {
    CheckCircle,
    Export,
    MagnifyingGlass,
    WarningCircle,
    X,
    XCircle,
} from "@phosphor-icons/react";
import { useEffect, useState } from "react";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { useLanguage, useTranslation } from "../../shared/i18n";
import { operationLabels } from "../chip-jobs/chipJobs";
import {
    exportHistory,
    type HistoryEntry,
    type HistoryOutcome,
    loadHistory,
} from "./historyClient";
import "./history.css";

/** The most rows drawn at once; the export holds every entry. */
const rowLimit = 500;

const extraLabels: Record<string, string> = {
    logicAutoFind: "history.logicAutoFind",
    spiAutodetect: "history.spiAutodetect",
    selfTest: "history.selfTest",
    sramTest: "history.sramTest",
};

const outcomeIcons = {
    passed: CheckCircle,
    failed: XCircle,
    error: WarningCircle,
} as const;

type Filter = "all" | "problems";

export function operationLabel(operation: string) {
    return (
        (operationLabels as Record<string, string>)[operation] ??
        extraLabels[operation] ??
        operation
    );
}

function seconds(millis: number) {
    return millis < 10_000
        ? (millis / 1000).toFixed(1)
        : Math.round(millis / 1000).toString();
}

export default function HistoryDialog({
    demo,
    onClose,
}: {
    demo: boolean;
    onClose: () => void;
}) {
    const t = useTranslation();
    const { locale } = useLanguage();
    const [entries, setEntries] = useState<HistoryEntry[] | null>(null);
    const [error, setError] = useState("");
    const [notice, setNotice] = useState("");
    const [query, setQuery] = useState("");
    const [filter, setFilter] = useState<Filter>("all");
    const [exporting, setExporting] = useState(false);

    useEffect(() => {
        let current = true;
        loadHistory(demo)
            .then((loaded) => current && setEntries(loaded))
            .catch((reason) => current && setError(String(reason)));
        return () => {
            current = false;
        };
    }, [demo]);

    const search = query.trim().toLowerCase();
    const matches = (entries ?? []).filter(
        (entry) =>
            (filter === "all" || entry.outcome !== "passed") &&
            (!search ||
                entry.chip.toLowerCase().includes(search) ||
                t(operationLabel(entry.operation))
                    .toLowerCase()
                    .includes(search)),
    );
    const time = new Intl.DateTimeFormat(locale, {
        dateStyle: "short",
        timeStyle: "medium",
    });

    async function saveCsv() {
        setExporting(true);
        try {
            const saved = await exportHistory(
                t("history.exportTitle"),
                t("history.csvFilter"),
            );
            setNotice(saved ? t("history.exported") : "");
        } catch (reason) {
            setNotice(
                t("history.couldNotExport", { error: t(String(reason)) }),
            );
        } finally {
            setExporting(false);
        }
    }

    return (
        <WorkspaceDialog
            titleId="history-title"
            onClose={onClose}
            className="dialog history-dialog"
        >
            <div className="dialog-heading">
                <h2 id="history-title">{t("history.title")}</h2>
                <span className="history-notice" role="status">
                    {notice}
                </span>
                {!demo && (
                    <button
                        type="button"
                        className="secondary"
                        disabled={!entries?.length || exporting}
                        onClick={() => void saveCsv()}
                    >
                        <Export size={14} aria-hidden="true" />
                        {t("history.exportCsv")}
                    </button>
                )}
                <button
                    type="button"
                    className="icon-button"
                    aria-label={t("history.close")}
                    onClick={onClose}
                >
                    <X size={16} />
                </button>
            </div>
            <div className="history-filters">
                <div className="history-search">
                    <MagnifyingGlass size={14} aria-hidden="true" />
                    <input
                        type="search"
                        aria-label={t("history.search")}
                        placeholder={t("history.search")}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                    />
                </div>
                <fieldset
                    className="buffer-switch"
                    aria-label={t("history.show")}
                >
                    {(["all", "problems"] as const).map((value) => (
                        <button
                            key={value}
                            type="button"
                            aria-pressed={filter === value}
                            onClick={() => setFilter(value)}
                        >
                            {t(`history.${value}`)}
                        </button>
                    ))}
                </fieldset>
            </div>
            <div className="history-table-wrap">
                {error ? (
                    <p className="history-empty" role="alert">
                        {t(error)}
                    </p>
                ) : !entries ? (
                    <p className="history-empty">{t("history.loading")}</p>
                ) : !matches.length ? (
                    <p className="history-empty">
                        {entries.length
                            ? t("history.noMatches")
                            : t("history.empty")}
                    </p>
                ) : (
                    <table className="history-table selectable">
                        <thead>
                            <tr>
                                <th scope="col">{t("history.time")}</th>
                                <th scope="col">{t("history.operation")}</th>
                                <th scope="col">{t("history.chip")}</th>
                                <th scope="col">{t("history.result")}</th>
                                <th scope="col" className="history-number">
                                    {t("history.seconds")}
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {matches.slice(0, rowLimit).map((entry, index) => (
                                <HistoryRow
                                    // Entries have no ID; the order is fixed while the dialog is open.
                                    // biome-ignore lint/suspicious/noArrayIndexKey: see above
                                    key={index}
                                    entry={entry}
                                    time={time.format(entry.startedUnixMs)}
                                />
                            ))}
                        </tbody>
                    </table>
                )}
            </div>
            {entries && entries.length > 0 && (
                <footer className="history-footer">
                    {matches.length > rowLimit
                        ? t("history.shownOf", {
                              shown: rowLimit,
                              count: matches.length,
                          })
                        : t("history.count", { count: matches.length })}
                </footer>
            )}
        </WorkspaceDialog>
    );
}

function HistoryRow({ entry, time }: { entry: HistoryEntry; time: string }) {
    const t = useTranslation();
    const Icon = outcomeIcons[entry.outcome];
    return (
        <tr data-outcome={entry.outcome}>
            <td className="history-time">{time}</td>
            <td>{t(operationLabel(entry.operation))}</td>
            <td className="history-chip">{entry.chip || "—"}</td>
            <td>
                <span className="history-result">
                    <Icon
                        size={14}
                        weight="fill"
                        aria-label={t(
                            `history.${entry.outcome satisfies HistoryOutcome}`,
                        )}
                    />
                    <span>{t(entry.detail)}</span>
                </span>
            </td>
            <td className="history-number">{seconds(entry.durationMs)}</td>
        </tr>
    );
}
