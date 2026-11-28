import { useState } from "react";
import { useTranslation } from "../../shared/i18n";
import type {
    CatalogEntry,
    ChipDetail,
    ChipIdentity,
    ProgrammerStatus,
} from "../../shared/contracts";
import type { Activity } from "../activity/StatusBar";
import { chipDetail } from "../chips/catalogClient";
import { demoEntries } from "../chips/demoCatalog";

/**
 * The auto-find dialog's state and its ties to the app: the busy flag, the
 * activity log, and selecting a matching part.
 */
export function useAutoFind({
    demo,
    busy,
    programmer,
    setBusy,
    setDrawerOpen,
    record,
    resetConnection,
    onChip,
}: {
    demo: boolean;
    busy: boolean;
    programmer: ProgrammerStatus | null;
    setBusy: (busy: boolean) => void;
    setDrawerOpen: (open: boolean) => void;
    record: (title: string, detail: string, state: Activity["state"]) => void;
    resetConnection: () => void;
    onChip: (chip: ChipDetail) => void;
}) {
    const t = useTranslation();
    const [open, setOpen] = useState(false);
    const [running, setRunning] = useState(false);
    const title = t("logic.autoFindTitle");

    async function select(match: ChipIdentity) {
        const entry: CatalogEntry = demoEntries.find(
            ({ name }) => name === match.name,
        ) ?? {
            ...match,
            category: "logic",
            support: {
                tier: "unavailable",
                evidence: null,
                reason: null,
                acknowledgeDestructive: false,
            },
        };
        try {
            onChip(await chipDetail(demo, entry));
            setOpen(false);
        } catch (reason) {
            record(
                title,
                t("chips.couldNotLoad", {
                    name: match.name,
                    error: t(String(reason)),
                }),
                "error",
            );
            setDrawerOpen(true);
        }
    }

    return {
        autoFindOpen: open,
        openAutoFind: () => setOpen(true),
        autoFindProps: {
            demo,
            blockedReason:
                busy && !running
                    ? t("operations.theProgrammerIsBusy")
                    : !programmer?.supported
                      ? t("operations.connectASupportedT48First")
                      : null,
            onClose: () => setOpen(false),
            onRunning: () => {
                setRunning(true);
                setBusy(true);
                record(title, t("logic.autoFindRunning"), "running");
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
            onSelect: (match: ChipIdentity) => void select(match),
        },
    };
}
