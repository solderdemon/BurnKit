import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import "./App.css";

function App() {
  const [status, setStatus] = useState("Перевірте підключення програматора.");
  const [checking, setChecking] = useState(false);

  async function checkProgrammer() {
    setChecking(true);
    setStatus("Пошук програматора…");
    try {
      await invoke("check_programmer");
      setStatus("Програматор знайдено та успішно відкрито.");
    } catch (error) {
      setStatus(`Не вдалося відкрити програматор: ${String(error)}`);
    } finally {
      setChecking(false);
    }
  }

  return (
    <main className="container">
      <h1>BurnKit</h1>
      <p>Інструмент для роботи з програматорами мікросхем.</p>
      <button onClick={checkProgrammer} disabled={checking}>
        {checking ? "Пошук…" : "Перевірити програматор"}
      </button>
      <p role="status">{status}</p>
    </main>
  );
}

export default App;
