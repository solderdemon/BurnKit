import { useEffect, useState } from "react";
import { useLanguage, useTranslation } from "../../shared/i18n";
import { type Counts, loadUsageStats, type UsageStats } from "./statsClient";
import "./stats.css";

const rows = [
    ["programmed", "stats.programmed"],
    ["verified", "stats.verified"],
    ["read", "stats.read"],
    ["tested", "stats.tested"],
] as const;

/** What the programmer did on this machine, from the first job on. */
export default function UsageStatsSection({ demo }: { demo: boolean }) {
    const t = useTranslation();
    const { locale } = useLanguage();
    const [stats, setStats] = useState<UsageStats | null>(null);

    useEffect(() => {
        let current = true;
        loadUsageStats(demo)
            .then((loaded) => current && setStats(loaded))
            .catch((error) =>
                console.error("Could not load the statistics", error),
            );
        return () => {
            current = false;
        };
    }, [demo]);

    if (!stats) return null;
    const number = new Intl.NumberFormat(locale);
    const count = ({ passed, failed }: Counts) => (
        <>
            {number.format(passed)}
            {failed > 0 && (
                <span className="stats-failed">
                    {t("stats.failed", { count: number.format(failed) })}
                </span>
            )}
        </>
    );

    return (
        <section className="usage-stats" aria-labelledby="usage-stats-title">
            <h3 id="usage-stats-title">{t("stats.title")}</h3>
            {stats.since === null ? (
                <p className="stats-empty">{t("stats.empty")}</p>
            ) : (
                <>
                    <dl>
                        {rows.map(([key, label]) => (
                            <div key={key}>
                                <dt>{t(label)}</dt>
                                <dd>{count(stats[key])}</dd>
                            </div>
                        ))}
                        <div>
                            <dt>{t("stats.busyTime")}</dt>
                            <dd>{duration(stats.busyMillis, t)}</dd>
                        </div>
                    </dl>
                    <p className="stats-since">
                        {t("stats.since", {
                            date: new Date(stats.since).toLocaleDateString(
                                locale,
                                { dateStyle: "medium" },
                            ),
                            jobs: number.format(stats.jobs),
                        })}
                    </p>
                </>
            )}
        </section>
    );
}

function duration(
    millis: number,
    t: (key: string, values?: Record<string, number>) => string,
) {
    const seconds = Math.round(millis / 1000);
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds % 3600) / 60);
    if (hours > 0) return t("stats.hoursMinutes", { hours, minutes });
    if (minutes > 0) return t("stats.minutes", { minutes });
    return t("stats.seconds", { seconds });
}
