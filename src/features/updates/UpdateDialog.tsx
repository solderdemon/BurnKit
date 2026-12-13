import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { X } from "@phosphor-icons/react";
import { useState } from "react";
import { useTranslation } from "../../shared/i18n";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import {
    type AvailableUpdate,
    type DownloadProgress,
    releasesUrl,
} from "./updateClient";
import "./updates.css";

const mebibyte = 1 << 20;

function openReleaseNotes(version: string) {
    const url = `${releasesUrl}/tag/v${version}`;
    if (isTauri())
        void openUrl(url).catch((error) =>
            console.error("Could not open the release notes", error),
        );
    else window.open(url, "_blank", "noopener");
}

/** Offers a newer version; installing it restarts BurnKit. */
export default function UpdateDialog({
    update,
    busy,
    onClose,
}: {
    update: AvailableUpdate;
    /** A chip job is running, which a restart would cut short. */
    busy: boolean;
    onClose: () => void;
}) {
    const t = useTranslation();
    const [installing, setInstalling] = useState(false);
    const [progress, setProgress] = useState<DownloadProgress | null>(null);
    const [error, setError] = useState<string | null>(null);

    async function install() {
        setInstalling(true);
        setError(null);
        try {
            await update.install(setProgress);
        } catch (reason) {
            setError(String(reason));
            setInstalling(false);
            setProgress(null);
        }
    }

    const close = () => {
        if (!installing) onClose();
    };
    return (
        <WorkspaceDialog titleId="update-title" onClose={close}>
            <div className="dialog-heading">
                <h2 id="update-title">
                    {t("updates.availableTitle", { version: update.version })}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    aria-label={t("updates.later")}
                    disabled={installing}
                    onClick={close}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <dl className="update-versions">
                <div>
                    <dt>{t("updates.installed")}</dt>
                    <dd>{update.currentVersion}</dd>
                </div>
                <div>
                    <dt>{t("updates.new")}</dt>
                    <dd>{update.version}</dd>
                </div>
            </dl>
            {installing && (
                <div className="update-progress">
                    <progress
                        max={progress?.total ?? undefined}
                        value={progress?.total ? progress.received : undefined}
                    />
                    <span>
                        {progress
                            ? t("updates.downloaded", {
                                  received: (
                                      progress.received / mebibyte
                                  ).toFixed(1),
                              })
                            : t("updates.starting")}
                    </span>
                </div>
            )}
            {busy && !installing && (
                <p className="notice">{t("updates.waitForJob")}</p>
            )}
            {error && <p className="update-error">{error}</p>}
            <div className="dialog-actions">
                <button
                    type="button"
                    className="secondary"
                    onClick={() => openReleaseNotes(update.version)}
                >
                    {t("updates.releaseNotes")}
                </button>
                <button
                    type="button"
                    className="secondary"
                    disabled={installing}
                    onClick={close}
                >
                    {t("updates.later")}
                </button>
                <button
                    type="button"
                    className="primary"
                    disabled={installing || busy}
                    onClick={() => void install()}
                >
                    {t("updates.install")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}
