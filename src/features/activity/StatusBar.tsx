import {
    CaretDown,
    CaretUp,
    CheckCircle,
    CircleNotch,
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
}: {
    programmer: ProgrammerStatus | null;
    connectionMessage: string;
    activity: Activity | null;
    progress: number | null;
    drawerOpen: boolean;
    onToggleDrawer: () => void;
}) {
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
                <strong role="status">{connectionMessage}</strong>
                {programmer && (
                    <span className="muted">
                        {programmer.model}
                        {programmer.firmware &&
                            ` · firmware ${programmer.firmware}`}
                    </span>
                )}
            </div>
            <button
                type="button"
                className="status-activity"
                aria-expanded={drawerOpen}
                aria-label={
                    drawerOpen ? "Hide activity log" : "Show activity log"
                }
                data-state={activity?.state}
                title={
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
                        : "Activity"}
                </span>
                {running && progress !== null && (
                    <progress
                        aria-label="Operation progress"
                        value={progress}
                        max={100}
                    />
                )}
                <Caret size={12} aria-hidden="true" />
            </button>
        </footer>
    );
}
