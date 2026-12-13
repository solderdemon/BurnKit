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
    const percent = new Intl.NumberFormat(locale, {
        maximumFractionDigits: 1,
    });
    const rate = ({ passed, failed }: Counts) =>
        // Rounding up to 100 would hide a failure.
        failed === 0
            ? percent.format(100)
            : percent.format(
                  Math.min(99.9, (passed / (passed + failed)) * 100),
              );

    return (
        <section className="usage-stats" aria-labelledby="usage-stats-title">
            <h3 id="usage-stats-title">{t("stats.title")}</h3>
            {stats.since === null ? (
                <p className="stats-empty">{t("stats.empty")}</p>
            ) : (
                <>
                    <table aria-labelledby="usage-stats-title">
                        <thead>
                            <tr>
                                <td />
                                <th scope="col">{t("stats.passed")}</th>
                                <th scope="col">{t("stats.failed")}</th>
                                <th scope="col">
                                    <abbr title={t("stats.rateTitle")}>%</abbr>
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {rows.map(([key, label]) => {
                                const counts = stats[key];
                                const empty =
                                    counts.passed + counts.failed === 0;
                                return (
                                    <tr key={key} data-empty={empty}>
                                        <th scope="row">{t(label)}</th>
                                        <td>{number.format(counts.passed)}</td>
                                        <td
                                            className={
                                                counts.failed > 0
                                                    ? "stats-failed"
                                                    : undefined
                                            }
                                        >
                                            {number.format(counts.failed)}
                                        </td>
                                        <td>{empty ? "—" : rate(counts)}</td>
                                    </tr>
                                );
                            })}
                        </tbody>
                    </table>
                    <dl>
                        <div>
                            <dt>{t("stats.busyTime")}</dt>
                            <dd>{duration(stats.busyMillis, t)}</dd>
                        </div>
                        <div>
                            <dt>
                                {t("stats.jobsSince", {
                                    date: new Date(
                                        stats.since,
                                    ).toLocaleDateString(locale, {
                                        dateStyle: "medium",
                                    }),
                                })}
                            </dt>
                            <dd>{number.format(stats.jobs)}</dd>
                        </div>
                    </dl>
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
