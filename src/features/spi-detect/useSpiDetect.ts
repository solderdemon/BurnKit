import { useState } from "react";
import type {
    CatalogEntry,
    ChipDetail,
    ChipIdentity,
    ProgrammerStatus,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import type { Activity } from "../activity/StatusBar";
import { chipDetail } from "../chips/catalogClient";

/**
 * The SPI autodetect dialog's state and its ties to the app: the busy
 * flag, the activity log, and selecting a matching part.
 */
export function useSpiDetect({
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
    const title = t("spiDetect.title");

    async function select(match: ChipIdentity) {
        const entry: CatalogEntry = {
            ...match,
            category: "spi",
            support: { reason: "Not supported for this chip." },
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
        spiDetectOpen: open,
        openSpiDetect: () => setOpen(true),
        spiDetectProps: {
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
                record(title, t("spiDetect.running"), "running");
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
