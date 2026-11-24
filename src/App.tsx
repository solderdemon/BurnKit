import { invoke } from "@tauri-apps/api/core";
import { useState } from "react";
import "./App.css";

function App() {
    const [status, setStatus] = useState("Check your programmer connection.");
    const [checking, setChecking] = useState(false);

    async function checkProgrammer() {
        setChecking(true);
        setStatus("Searching for a programmer…");
        try {
            await invoke("check_programmer");
            setStatus("Programmer found and opened successfully.");
        } catch (error) {
            setStatus(`Could not open programmer: ${String(error)}`);
        } finally {
            setChecking(false);
        }
    }

    return (
        <main className="container">
            <h1>BurnKit</h1>
            <p>A tool for working with chip programmers.</p>
            <button type="button" onClick={checkProgrammer} disabled={checking}>
                {checking ? "Searching…" : "Check programmer"}
            </button>
            <p role="status">{status}</p>
        </main>
    );
}

export default App;
