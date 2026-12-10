import {
    createContext,
    useContext,
    useEffect,
    useState,
    type ReactNode,
} from "react";
import i18n from "i18next";
import { translateMessage } from "./messages";
import { invoke, isTauri } from "@tauri-apps/api/core";
import {
    I18nextProvider,
    initReactI18next,
    useTranslation as useI18nextTranslation,
} from "react-i18next";
const localeFiles = import.meta.glob<Record<string, string>>(
    "./locales/*/*.json",
    { eager: true, import: "default" },
);

function catalog(language: string) {
    return Object.fromEntries(
        Object.entries(localeFiles)
            .filter(([path]) => path.includes(`/locales/${language}/`))
            .flatMap(([path, entries]) => {
                const category =
                    path.split("/").pop()?.replace(".json", "") ?? "common";
                return Object.entries(entries).map(([key, value]) => [
                    `${category}.${key}`,
                    value,
                ]);
            }),
    );
}
const en = catalog("en");
const uk = catalog("uk");
// Backend and catalog values are still English strings; map known messages to catalog keys.
const messageKeys = new Map(
    Object.entries(en).map(([key, value]) => [value, key]),
);

type Preference = "system" | "en" | "uk";
type Locale = "en" | "uk";
const storageKey = "burnkit.language";

function systemLocale(): Locale {
    for (const language of navigator.languages?.length
        ? navigator.languages
        : [navigator.language]) {
        const base = language.toLowerCase().split("-")[0];
        if (base === "uk" || base === "en") return base;
    }
    return "en";
}

function readPreference(): Preference {
    try {
        const saved = localStorage.getItem(storageKey);
        return saved === "en" || saved === "uk" ? saved : "system";
    } catch {
        return "system";
    }
}

void i18n.use(initReactI18next).init({
    resources: { en: { translation: en }, uk: { translation: uk } },
    lng: readPreference() === "system" ? systemLocale() : readPreference(),
    fallbackLng: "en",
    keySeparator: false,
    interpolation: { escapeValue: false },
    initAsync: false,
});

const Context = createContext<{
    locale: Locale;
    preference: Preference;
    setPreference: (value: Preference) => void;
}>({
    locale: "en",
    preference: "system",
    setPreference: () => {},
});

export function LanguageProvider({ children }: { children: ReactNode }) {
    const [preference, updatePreference] = useState<Preference>(readPreference);
    const [system, setSystem] = useState(systemLocale);
    useEffect(() => {
        const update = () => setSystem(systemLocale());
        window.addEventListener("languagechange", update);
        return () => window.removeEventListener("languagechange", update);
    }, []);
    const locale = preference === "system" ? system : preference;
    useEffect(() => {
        document.documentElement.lang = locale;
        void i18n.changeLanguage(locale);
        if (isTauri()) {
            void invoke("localize_file_menu", {
                text: {
                    file: i18n.t("app.fileMenu"),
                    items: [
                        ["open-image", i18n.t("buffers.openImage")],
                        ["save-image", i18n.t("buffers.saveAs")],
                        ["open-project", i18n.t("project.open")],
                        ["save-project", i18n.t("project.save")],
                    ],
                },
            }).catch((error) =>
                console.error("Could not update the native menu", error),
            );
        }
    }, [locale]);
    function setPreference(value: Preference) {
        updatePreference(value);
        try {
            localStorage.setItem(storageKey, value);
        } catch {
            /* Storage can be unavailable. */
        }
    }
    return (
        <I18nextProvider i18n={i18n}>
            <Context.Provider value={{ locale, preference, setPreference }}>
                {children}
            </Context.Provider>
        </I18nextProvider>
    );
}

export function useLanguage() {
    return useContext(Context);
}
export function useTranslation() {
    const { t } = useI18nextTranslation();
    const translate = (
        text: string,
        values?: Record<string, string | number>,
    ) => t(messageKeys.get(text) ?? text, { defaultValue: text, ...values });
    return (text: string, values?: Record<string, string | number>) =>
        values
            ? translate(text, values)
            : (translateMessage(text, translate) ?? translate(text));
}
