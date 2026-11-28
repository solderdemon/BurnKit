import { useState } from "react";
import { useTranslation } from "../../shared/i18n";
import type { ProgrammerStatus } from "../../shared/contracts";
import type { Activity } from "../activity/StatusBar";
import type { DemoResponse } from "../chip-jobs/chipJobs";

/**
 * The Diagnostics dialog's state and its ties to the app: the busy flag
 * and the activity log.
 */
export function useSelfTest({
    demo,
    scenario,
    busy,
    programmer,
    setBusy,
    setDrawerOpen,
    record,
    resetConnection,
}: {
    demo: boolean;
    scenario: DemoResponse;
    busy: boolean;
    programmer: ProgrammerStatus | null;
    setBusy: (busy: boolean) => void;
    setDrawerOpen: (open: boolean) => void;
    record: (title: string, detail: string, state: Activity["state"]) => void;
    resetConnection: () => void;
}) {
    const t = useTranslation();
    const [open, setOpen] = useState(false);
    const [running, setRunning] = useState(false);
    const title = t("selfTest.title");

    return {
        diagnosticsOpen: open,
        openDiagnostics: () => setOpen(true),
        diagnosticsProps: {
            demo,
            scenario,
            programmer,
            busyReason:
                busy && !running ? t("operations.theProgrammerIsBusy") : null,
            onClose: () => setOpen(false),
            onRunning: () => {
                setRunning(true);
                setBusy(true);
                record(title, t("selfTest.running"), "running");
            },
            onFinished: (
                detail: string,
                state: "success" | "error",
                requiresReconnect: boolean,
            ) => {
                setRunning(false);
                setBusy(false);
                record(title, detail, state);
                if (requiresReconnect) resetConnection();
                if (state === "error") setDrawerOpen(true);
            },
        },
    };
}
