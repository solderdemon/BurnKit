import { useTranslation } from "../../shared/i18n";
import WorkspaceDialog from "../../shared/WorkspaceDialog";

/** Asked once, before anything else: whether BurnKit may check for updates. */
export default function UpdateConsentDialog({
    onAnswer,
}: {
    onAnswer: (enabled: boolean) => void;
}) {
    const t = useTranslation();
    return (
        // Closing without an answer asks again on the next launch.
        <WorkspaceDialog titleId="update-consent-title" onClose={() => {}}>
            <div className="dialog-heading">
                <h2 id="update-consent-title">{t("updates.consentTitle")}</h2>
            </div>
            <p>{t("updates.consentDetail")}</p>
            <div className="dialog-actions">
                <button
                    type="button"
                    className="secondary"
                    onClick={() => onAnswer(false)}
                >
                    {t("updates.dontCheck")}
                </button>
                <button
                    type="button"
                    className="primary"
                    onClick={() => onAnswer(true)}
                >
                    {t("updates.checkAutomatically")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}
