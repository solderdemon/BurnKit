import React from "react";
import ReactDOM from "react-dom/client";
import "./app/base.css";
import "./shared/controls.css";
import "./shared/dialog.css";
import App from "./app/App";
import { initializeTheme } from "./features/settings/theme";
import Tooltip from "./shared/Tooltip";
import { LanguageProvider } from "./shared/i18n";

initializeTheme();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
        <LanguageProvider>
            <App />
            <Tooltip />
        </LanguageProvider>
    </React.StrictMode>,
);
