import { useEffect, useRef, useState } from "react";
import { useTranslation } from "../../shared/i18n";
import { saveProgramLog } from "./programLogClient";

/** The steps of the current run as they happen; the last line is its result. */
export default function ProgramLog({
    lines,
    state,
    demo,
    heading,
    saveTitle,
    fileType,
    onSaving,
}: {
    lines: string[];
    state?: "running" | "success" | "error";
    demo: boolean;
    /** What the saved file says before the log. */
    heading: string[];
    saveTitle: string;
    fileType: string;
    onSaving: (saving: boolean) => void;
}) {
    const t = useTranslation();
    const log = useRef<HTMLDivElement>(null);
    const [message, setMessage] = useState("");
    const [saving, setSaving] = useState(false);
    const finished = state === "success" || state === "error";

    // biome-ignore lint/correctness/useExhaustiveDependencies: Each new line scrolls into view.
    useEffect(() => {
        if (log.current) log.current.scrollTop = log.current.scrollHeight;
    }, [lines]);
    useEffect(() => {
        if (state === "running") setMessage("");
    }, [state]);

    async function save() {
        setSaving(true);
        onSaving(true);
        setMessage("");
        try {
            const saved = await saveProgramLog(
                demo,
                [...heading, "", ...lines, ""].join("\n"),
                saveTitle,
                fileType,
            );
            if (saved) setMessage(t("operations.logSaved"));
        } catch (error) {
            setMessage(
                t("operations.couldNotSaveLog", { error: t(String(error)) }),
            );
        } finally {
            setSaving(false);
            onSaving(false);
        }
    }

    return (
        <section className="program-log" aria-label={t("operations.log")}>
            <div
                ref={log}
                className="program-log-lines selectable"
                role="log"
                // biome-ignore lint/a11y/noNoninteractiveTabindex: The log scrolls with the keyboard.
                tabIndex={0}
            >
                {lines.map((line, index) => (
                    <div
                        // biome-ignore lint/suspicious/noArrayIndexKey: Lines are only appended.
                        key={index}
                        data-result={
                            finished && index === lines.length - 1
                                ? state
                                : undefined
                        }
                    >
                        {line}
                    </div>
                ))}
            </div>
            {finished && (
                <footer>
                    {message && <span role="status">{message}</span>}
                    <button
                        type="button"
                        className="text-button"
                        disabled={saving}
                        onClick={() => void save()}
                    >
                        {t("operations.saveLog")}
                    </button>
                </footer>
            )}
        </section>
    );
}
