import { useTranslation } from "../../shared/i18n";
import {
    ClockCounterClockwise,
    Copy,
    FloppyDisk,
    Trash,
    X,
} from "@phosphor-icons/react";
import { useState } from "react";
import { saveJobTrace } from "./jobTraceClient";
import { type Activity, ActivityIcon } from "./StatusBar";

export default function ActivityPanel({
    entries,
    progress,
    demo,
    onClear,
    onClose,
    onHistory,
}: {
    entries: Activity[];
    progress: number | null;
    demo: boolean;
    onClear: () => void;
    onClose: () => void;
    /** Opens the operation history of every session. */
    onHistory: () => void;
}) {
    const t = useTranslation();
    const [notice, setNotice] = useState<{ id?: number; message: string }>();
    const [savingTrace, setSavingTrace] = useState(false);
    const latest = entries[entries.length - 1];
    const noticeMessage = notice?.id === latest?.id ? notice?.message : "";
    const running = latest?.state === "running";

    async function copyLog() {
        let message = t("activity.copied");
        try {
            await navigator.clipboard.writeText(
                entries
                    .map(
                        ({ time, title, detail }) =>
                            `[${time}] ${title}: ${detail}`,
                    )
                    .join("\n"),
            );
        } catch {
            message = t("activity.couldNotCopyTheLog");
        }
        setNotice({ id: latest?.id, message });
    }

    async function saveTrace() {
        setSavingTrace(true);
        let message = "";
        try {
            const saved = await saveJobTrace(
                t("activity.saveUsbTraceTitle"),
                t("activity.usbTraceFilter"),
            );
            if (saved) message = t("activity.usbTraceSaved");
        } catch (error) {
            message = t("activity.couldNotSaveUsbTrace", {
                error: t(String(error)),
            });
        } finally {
            setSavingTrace(false);
        }
        setNotice({ id: latest?.id, message });
    }

    return (
        <section className="activity" aria-label={t("activity.activity")}>
            <div className="activity-heading">
                <h2>{t("activity.activity")}</h2>
                <span role="status">{noticeMessage}</span>
                <button
                    type="button"
                    className="text-button"
                    aria-haspopup="dialog"
                    onClick={onHistory}
                >
                    <ClockCounterClockwise size={14} aria-hidden="true" />{" "}
                    {t("history.open")}
                </button>
                <button
                    type="button"
                    className="text-button"
                    disabled={!entries.length}
                    onClick={() => void copyLog()}
                >
                    <Copy size={14} aria-hidden="true" /> {t("activity.copy")}
                </button>
                {!demo && (
                    <span
                        className="tooltip-anchor"
                        data-tooltip={t("activity.usbTraceHint")}
                    >
                        <button
                            type="button"
                            className="text-button"
                            disabled={!entries.length || running || savingTrace}
                            onClick={() => void saveTrace()}
                        >
                            <FloppyDisk size={14} aria-hidden="true" />{" "}
                            {t("activity.saveUsbTrace")}
                        </button>
                    </span>
                )}
                <button
                    type="button"
                    className="text-button"
                    disabled={!entries.length || running}
                    onClick={onClear}
                >
                    <Trash size={14} aria-hidden="true" /> {t("activity.clear")}
                </button>
                <button
                    type="button"
                    className="icon-button"
                    aria-label={t("activity.closeActivityLog")}
                    onClick={onClose}
                >
                    <X size={14} aria-hidden="true" />
                </button>
            </div>
            {entries.length ? (
                <ol className="activity-list selectable">
                    {entries
                        .map((entry, index) => {
                            const current = index === entries.length - 1;
                            return (
                                <li key={entry.id} data-state={entry.state}>
                                    <ActivityIcon state={entry.state} />
                                    <time>{entry.time}</time>
                                    <p
                                        role={
                                            !current
                                                ? undefined
                                                : entry.state === "error"
                                                  ? "alert"
                                                  : "status"
                                        }
                                    >
                                        <strong>{entry.title}</strong>
                                        {" · "}
                                        {entry.detail}
                                    </p>
                                    {current &&
                                        entry.state === "running" &&
                                        progress !== null && (
                                            <div className="activity-progress">
                                                <progress
                                                    aria-label={t(
                                                        "Operation progress",
                                                    )}
                                                    value={progress}
                                                    max={100}
                                                />
                                                {progress}%
                                            </div>
                                        )}
                                </li>
                            );
                        })
                        .reverse()}
                </ol>
            ) : (
                <p className="activity-empty">{t("activity.noActivityYet")}</p>
            )}
        </section>
    );
}
