import React from "react";
import ReactDOM from "react-dom/client";
import "./app/base.css";
import "./shared/dialog.css";
import App from "./app/App";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
        <App />
    </React.StrictMode>,
);
