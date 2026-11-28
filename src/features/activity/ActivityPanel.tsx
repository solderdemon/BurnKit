import { useTranslation } from "../../shared/i18n";
import { Copy, Trash, X } from "@phosphor-icons/react";
import { useState } from "react";
import { type Activity, ActivityIcon } from "./StatusBar";

export default function ActivityPanel({
    entries,
    progress,
    onClear,
    onClose,
}: {
    entries: Activity[];
    progress: number | null;
    onClear: () => void;
    onClose: () => void;
}) {
    const t = useTranslation();
    const [copied, setCopied] = useState<{ id?: number; message: string }>();
    const latest = entries[entries.length - 1];
    const copyMessage = copied?.id === latest?.id ? copied?.message : "";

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
        setCopied({ id: latest?.id, message });
    }

    return (
        <section className="activity" aria-label={t("activity.activity")}>
            <div className="activity-heading">
                <h2>{t("activity.activity")}</h2>
                <span role="status">{copyMessage}</span>
                <button
                    type="button"
                    className="text-button"
                    disabled={!entries.length}
                    onClick={() => void copyLog()}
                >
                    <Copy size={14} aria-hidden="true" /> {t("activity.copy")}
                </button>
                <button
                    type="button"
                    className="text-button"
                    disabled={!entries.length || latest?.state === "running"}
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
