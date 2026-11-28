import { isTauri } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useTranslation } from "../../shared/i18n";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { statusUrl } from "./firstLaunch";

function openStatus() {
    if (isTauri())
        void openUrl(statusUrl).catch((error) =>
            console.error("Could not open the support status", error),
        );
    else window.open(statusUrl, "_blank", "noopener");
}

/** Shown once, on the first launch: where chip settings come from. */
export default function FirstLaunchNotice({
    onDismiss,
}: {
    onDismiss: () => void;
}) {
    const t = useTranslation();
    return (
        <WorkspaceDialog titleId="first-launch-title" onClose={onDismiss}>
            <div className="dialog-heading">
                <h2 id="first-launch-title">{t("welcome.title")}</h2>
            </div>
            <p>{t("welcome.source")}</p>
            <p>{t("welcome.advice")}</p>
            <div className="dialog-actions">
                <button
                    type="button"
                    className="secondary"
                    onClick={openStatus}
                >
                    {t("welcome.status")}
                </button>
                <button type="button" className="primary" onClick={onDismiss}>
                    {t("welcome.gotIt")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}
