import { GearSix, X } from "@phosphor-icons/react";
import { useState } from "react";
import WorkspaceDialog from "../shared/WorkspaceDialog";
import { useLanguage, useTranslation } from "../shared/i18n";

export default function LanguageSettings() {
    const [open, setOpen] = useState(false);
    const { preference, setPreference } = useLanguage();
    const t = useTranslation();
    return (
        <>
            <button
                type="button"
                className="tool-button icon-only"
                aria-label={t("app.settings")}
                title={t("app.settings")}
                onClick={() => setOpen(true)}
            >
                <GearSix size={18} aria-hidden="true" />
            </button>
            {open && (
                <WorkspaceDialog
                    titleId="settings-title"
                    onClose={() => setOpen(false)}
                >
                    <div className="dialog-heading">
                        <h2 id="settings-title">{t("app.settings")}</h2>
                        <button
                            type="button"
                            className="icon-button"
                            aria-label={t("app.closeSettings")}
                            onClick={() => setOpen(false)}
                        >
                            <X size={16} />
                        </button>
                    </div>
                    <label htmlFor="language-select">{t("app.language")}</label>{" "}
                    <select
                        id="language-select"
                        value={preference}
                        onChange={(event) =>
                            setPreference(
                                event.target.value as "system" | "en" | "uk",
                            )
                        }
                    >
                        <option value="system">{t("app.systemDefault")}</option>
                        <option value="uk">Українська</option>
                        <option value="en">English</option>
                    </select>
                </WorkspaceDialog>
            )}
        </>
    );
}
