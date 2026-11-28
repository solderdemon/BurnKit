import React from "react";
import ReactDOM from "react-dom/client";
import "./app/base.css";
import "./shared/dialog.css";
import App from "./app/App";
import { LanguageProvider } from "./shared/i18n";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
        <LanguageProvider>
            <App />
        </LanguageProvider>
    </React.StrictMode>,
);
