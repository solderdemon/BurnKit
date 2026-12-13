import { useEffect, useState } from "react";
import { useTranslation } from "../../shared/i18n";
import { canUpdate, currentVersion } from "./updateClient";
import {
    checkForUpdates,
    openUpdatePrompt,
    setChecksEnabled,
    useUpdateState,
} from "./updateStore";
import "./updates.css";

/** The installed version, the launch-check preference, and a manual check. */
export default function UpdatesSection({ demo }: { demo: boolean }) {
    const t = useTranslation();
    const { checksEnabled, status, update, error } = useUpdateState();
    const [version, setVersion] = useState<string | null>(null);

    useEffect(() => {
        let current = true;
        currentVersion(demo)
            .then((loaded) => current && setVersion(loaded))
            .catch((reason) =>
                console.error("Could not read the version", reason),
            );
        return () => {
            current = false;
        };
    }, [demo]);

    if (!canUpdate(demo)) return null;
    return (
        <section className="updates" aria-labelledby="updates-title">
            <h3 id="updates-title">{t("updates.title")}</h3>
            <dl className="update-versions">
                <div>
                    <dt>{t("updates.installed")}</dt>
                    <dd>{version ?? "…"}</dd>
                </div>
            </dl>
            <label className="updates-auto">
                <input
                    type="checkbox"
                    checked={checksEnabled === true}
                    onChange={(event) =>
                        setChecksEnabled(event.target.checked, demo)
                    }
                />
                {t("updates.checkAtLaunch")}
            </label>
            <div className="updates-check">
                {status === "available" && update ? (
                    <button
                        type="button"
                        className="primary"
                        onClick={openUpdatePrompt}
                    >
                        {t("updates.installVersion", {
                            version: update.version,
                        })}
                    </button>
                ) : (
                    <button
                        type="button"
                        className="secondary"
                        disabled={status === "checking"}
                        onClick={() => void checkForUpdates(demo, true)}
                    >
                        {t("updates.checkNow")}
                    </button>
                )}
                <span role="status">
                    {status === "checking" && t("updates.checking")}
                    {status === "current" && t("updates.upToDate")}
                </span>
            </div>
            {status === "failed" && error && (
                <p className="update-error">{error}</p>
            )}
        </section>
    );
}
