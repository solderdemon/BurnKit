import { useEffect, useState } from "react";
import { useLanguage, useTranslation } from "../../shared/i18n";
import {
    type AlgorithmStatus,
    type InstallProgress,
    installAlgorithms,
    loadAlgorithmStatus,
} from "./algorithmsClient";
import "./algorithms.css";

const mebibyte = 1 << 20;

/** The T56 and T76 FPGA algorithms, built from the XGPro installers. */
export default function AlgorithmsSection({ demo }: { demo: boolean }) {
    const t = useTranslation();
    const { locale } = useLanguage();
    const [status, setStatus] = useState<AlgorithmStatus | null>(null);
    const [installing, setInstalling] = useState(false);
    const [progress, setProgress] = useState<InstallProgress | null>(null);
    const [error, setError] = useState<string | null>(null);

    useEffect(() => {
        let current = true;
        loadAlgorithmStatus(demo)
            .then((loaded) => current && setStatus(loaded))
            .catch((reason) => current && setError(String(reason)));
        return () => {
            current = false;
        };
    }, [demo]);

    async function install(fromFiles: boolean) {
        setInstalling(true);
        setProgress(null);
        setError(null);
        try {
            const installed = await installAlgorithms(
                demo,
                fromFiles,
                t("algorithms.pickTitle"),
                t("algorithms.installers"),
                setProgress,
            );
            if (installed) setStatus(installed);
        } catch (reason) {
            setError(String(reason));
        } finally {
            setInstalling(false);
            setProgress(null);
        }
    }

    const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
    const megabytes = (bytes: number) => number.format(bytes / mebibyte);
    const installedAt = status?.installedUnixMs;

    return (
        <section className="algorithms" aria-labelledby="algorithms-title">
            <h3 id="algorithms-title">{t("algorithms.title")}</h3>
            <dl>
                <div>
                    <dt>{t("algorithms.status")}</dt>
                    <dd>
                        {status === null
                            ? "–"
                            : installedAt == null
                              ? t("algorithms.missing")
                              : new Intl.DateTimeFormat(locale, {
                                    dateStyle: "medium",
                                }).format(installedAt)}
                    </dd>
                </div>
            </dl>
            {installing && (
                <p className="algorithms-progress" aria-live="polite">
                    {progress === null
                        ? t("algorithms.starting")
                        : progress.kind === "download"
                          ? t(
                                progress.total === null
                                    ? "algorithms.downloadingUnknown"
                                    : "algorithms.downloading",
                                {
                                    archive: progress.archive,
                                    received: megabytes(progress.received),
                                    total: megabytes(progress.total ?? 0),
                                },
                            )
                          : t("algorithms.extracting", {
                                archive: progress.archive,
                                done: progress.done,
                                total: progress.total,
                            })}
                </p>
            )}
            {error && (
                <p className="algorithms-error" role="alert">
                    {t(error)}
                </p>
            )}
            <div className="algorithms-actions">
                <button
                    type="button"
                    className="secondary"
                    disabled={installing}
                    onClick={() => install(false)}
                >
                    {t(
                        installedAt == null
                            ? "algorithms.download"
                            : "algorithms.update",
                    )}
                </button>
                <button
                    type="button"
                    className="secondary"
                    disabled={installing}
                    onClick={() => install(true)}
                >
                    {t("algorithms.fromFiles")}
                </button>
            </div>
        </section>
    );
}
