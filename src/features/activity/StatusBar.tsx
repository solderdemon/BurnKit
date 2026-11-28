import { useTranslation } from "../../shared/i18n";
import {
    CaretDown,
    CaretUp,
    CheckCircle,
    CircleNotch,
    Stethoscope,
    WarningCircle,
} from "@phosphor-icons/react";
import type { ProgrammerStatus } from "../../shared/contracts";
import "./activity.css";

export type Activity = {
    id: number;
    title: string;
    detail: string;
    state: "running" | "success" | "error";
    time: string;
};

export function ActivityIcon({ state }: { state: Activity["state"] }) {
    const Icon =
        state === "running"
            ? CircleNotch
            : state === "success"
              ? CheckCircle
              : WarningCircle;
    return (
        <Icon
            className={
                state === "running" ? "activity-icon spin" : "activity-icon"
            }
            size={15}
            weight={state === "running" ? "bold" : "fill"}
            aria-hidden="true"
        />
    );
}

export default function StatusBar({
    programmer,
    connectionMessage,
    activity,
    progress,
    drawerOpen,
    onToggleDrawer,
    onDiagnostics,
}: {
    programmer: ProgrammerStatus | null;
    connectionMessage: string;
    activity: Activity | null;
    progress: number | null;
    drawerOpen: boolean;
    onToggleDrawer: () => void;
    /** Opens the Diagnostics area, which needs no chip. */
    onDiagnostics: () => void;
}) {
    const t = useTranslation();
    const running = activity?.state === "running";
    const Caret = drawerOpen ? CaretDown : CaretUp;
    return (
        <footer className="statusbar">
            <div className="status-connection">
                <span
                    className="status-dot"
                    data-state={
                        programmer?.supported
                            ? "connected"
                            : programmer
                              ? "warning"
                              : undefined
                    }
                />
                <strong role="status">{t(connectionMessage)}</strong>
                {programmer && (
                    <span className="muted">
                        {programmer.model}
                        {` · ${t("activity.zifSocket", { count: programmer.socketPins })}`}
                        {programmer.firmware &&
                            ` · ${t("activity.firmware")} ${programmer.firmware}`}
                    </span>
                )}
                <button
                    type="button"
                    className="status-diagnostics"
                    aria-haspopup="dialog"
                    aria-label={t("selfTest.openDiagnostics")}
                    data-tooltip={t("selfTest.openDiagnostics")}
                    onClick={onDiagnostics}
                >
                    <Stethoscope size={14} aria-hidden="true" />
                    <span>{t("selfTest.diagnostics")}</span>
                </button>
            </div>
            <button
                type="button"
                className="status-activity"
                aria-expanded={drawerOpen}
                aria-label={
                    drawerOpen
                        ? t("activity.hideActivityLog")
                        : t("activity.showActivityLog")
                }
                data-state={activity?.state}
                data-tooltip={
                    activity
                        ? `${activity.title}: ${activity.detail}`
                        : undefined
                }
                onClick={onToggleDrawer}
            >
                {activity && <ActivityIcon state={activity.state} />}
                <span className="status-summary">
                    {activity
                        ? `${activity.title} · ${activity.detail}`
                        : t("activity.activity")}
                </span>
                {running && progress !== null && (
                    <progress
                        aria-label={t("activity.operationProgress")}
                        value={progress}
                        max={100}
                    />
                )}
                <Caret size={12} aria-hidden="true" />
            </button>
        </footer>
    );
}
