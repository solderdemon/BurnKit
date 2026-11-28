import type { Activity } from "../features/activity/StatusBar";
import { useTranslation } from "../shared/i18n";
import type { ProgrammerStatus } from "../shared/contracts";
import type { DemoState } from "./DemoControls";

/** The demo's connection states: a fake T48, a running job, a failure. */
export function useDemoState({
    setProgrammer,
    clearObservedId,
    setConnectionMessage,
    setBusy,
    setProgress,
    setDrawerOpen,
    record,
}: {
    setProgrammer: (programmer: ProgrammerStatus | null) => void;
    clearObservedId: () => void;
    setConnectionMessage: (message: string) => void;
    setBusy: (busy: boolean) => void;
    setProgress: (progress: number | null) => void;
    setDrawerOpen: (open: boolean) => void;
    record: (title: string, detail: string, state: Activity["state"]) => void;
}) {
    const t = useTranslation();
    return function simulateDemoState(state: DemoState) {
        const connected = state === "ready" || state === "running";
        setProgrammer(
            connected
                ? {
                      model: "T48",
                      firmware: "demo",
                      supported: true,
                      socketPins: 40,
                  }
                : null,
        );
        if (!connected) clearObservedId();
        setConnectionMessage(connected ? "Connected" : "Not connected");
        setBusy(state === "running");
        if (state === "running") setProgress(42);
        if (state !== "ready") setDrawerOpen(true);
        const [title, detail, result] = (
            {
                disconnected: [
                    "Connection lost",
                    "Simulated disconnection.",
                    "error",
                ],
                ready: ["Connection check", t("app.demoFirmware"), "success"],
                running: ["Simulated read", t("app.demoTransfer"), "running"],
                failed: [
                    "Simulated read failed",
                    "Programmer disconnected during transfer.",
                    "error",
                ],
            } as const
        )[state];
        record(t(title), t(detail), result);
    };
}
