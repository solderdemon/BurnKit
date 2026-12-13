import { GearSix, Monitor, Moon, Sun, X } from "@phosphor-icons/react";
import { useState } from "react";
import Select from "../../shared/Select";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { useLanguage, useTranslation } from "../../shared/i18n";
import AlgorithmsSection from "../algorithms/AlgorithmsSection";
import UsageStatsSection from "../stats/UsageStatsSection";
import UpdatesSection from "../updates/UpdatesSection";
import { getThemePreference, setThemePreference } from "./theme";
import "./settings.css";

const themeOptions = [
    { value: "system", icon: Monitor, label: "app.systemDefault" },
    { value: "light", icon: Sun, label: "app.lightTheme" },
    { value: "dark", icon: Moon, label: "app.darkTheme" },
] as const;

export default function Settings({ demo }: { demo: boolean }) {
    const [open, setOpen] = useState(false);
    const [theme, setTheme] = useState(getThemePreference);
    const { preference: language, setPreference: setLanguage } = useLanguage();
    const t = useTranslation();
    return (
        <>
            <button
                type="button"
                className="tool-button icon-only"
                aria-label={t("app.settings")}
                data-tooltip={t("app.settings")}
                onClick={() => setOpen(true)}
            >
                <GearSix size={18} aria-hidden="true" />
            </button>
            {open && (
                <WorkspaceDialog
                    titleId="settings-title"
                    onClose={() => setOpen(false)}
                    className="dialog settings-dialog"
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
                    <div className="settings-fields">
                        <span id="theme-label">{t("app.theme")}</span>
                        <div
                            className="theme-options"
                            role="radiogroup"
                            aria-labelledby="theme-label"
                        >
                            {themeOptions.map(
                                ({ value, icon: Icon, label }) => (
                                    <label key={value} data-tooltip={t(label)}>
                                        <input
                                            type="radio"
                                            name="theme"
                                            value={value}
                                            aria-label={t(label)}
                                            checked={theme === value}
                                            onChange={() => {
                                                setThemePreference(value);
                                                setTheme(value);
                                            }}
                                        />
                                        <Icon size={16} aria-hidden="true" />
                                    </label>
                                ),
                            )}
                        </div>
                        <label htmlFor="language-select">
                            {t("app.language")}
                        </label>
                        <Select
                            id="language-select"
                            value={language}
                            onChange={setLanguage}
                            options={[
                                {
                                    value: "system",
                                    label: t("app.systemDefault"),
                                },
                                {
                                    value: "uk",
                                    label: "Українська",
                                    decoration: "🇺🇦",
                                },
                                {
                                    value: "en",
                                    label: "English",
                                    decoration: "🇬🇧",
                                },
                            ]}
                        />
                    </div>
                    <AlgorithmsSection demo={demo} />
                    <UpdatesSection demo={demo} />
                    <UsageStatsSection demo={demo} />
                </WorkspaceDialog>
            )}
        </>
    );
}
