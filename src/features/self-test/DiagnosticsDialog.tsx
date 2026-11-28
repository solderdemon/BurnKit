import { Warning, X } from "@phosphor-icons/react";
import { useState } from "react";
import { useTranslation } from "../../shared/i18n";
import type { ProgrammerStatus, SelfTestReport } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { chipJobError, type DemoResponse } from "../chip-jobs/chipJobs";
import SelfTestResults from "./SelfTestResults";
import {
    runSelfTest,
    selfTestSummary,
    testedFirmware,
    unavailableReason,
} from "./selfTest";
import "./SelfTest.css";

function firmwareState(demo: boolean, programmer: ProgrammerStatus) {
    if (demo) return "selfTest.firmwareDemo";
    if (programmer.model !== "T48") return "selfTest.firmwareNotQualified";
    return programmer.firmware === testedFirmware
        ? "selfTest.firmwareMatches"
        : "selfTest.firmwareDiffers";
}

/**
 * The Diagnostics area: the connected programmer, read-only, and its
 * self-test, which needs an empty socket and the user's word for it.
 */
export default function DiagnosticsDialog({
    demo,
    scenario,
    programmer,
    busyReason,
    onClose,
    onRunning,
    onFinished,
}: {
    demo: boolean;
    scenario: DemoResponse;
    programmer: ProgrammerStatus | null;
    /** Why no test can start now, such as another job running. */
    busyReason: string | null;
    onClose: () => void;
    onRunning: () => void;
    onFinished: (
        detail: string,
        state: "success" | "error",
        requiresReconnect: boolean,
    ) => void;
}) {
    const t = useTranslation();
    const [confirmed, setConfirmed] = useState(false);
    const [running, setRunning] = useState(false);
    const [report, setReport] = useState<SelfTestReport | null>(null);
    const [error, setError] = useState<string | null>(null);
    const unavailable = unavailableReason(programmer);
    const blocked = unavailable ? t(unavailable) : busyReason;

    async function start() {
        if (!confirmed || running || blocked) return;
        setRunning(true);
        setReport(null);
        setError(null);
        onRunning();
        try {
            const result = await runSelfTest(
                demo,
                scenario,
                confirmed,
                () => {},
            );
            if (result.kind === "selfTest") {
                setReport(result);
                onFinished(
                    selfTestSummary(result, t),
                    result.passed ? "success" : "error",
                    false,
                );
            } else if (result.kind === "operationError") {
                setError(result.message);
                onFinished(
                    t(result.message),
                    "error",
                    result.requiresReconnect,
                );
            }
        } catch (rejection) {
            const message = chipJobError(rejection);
            setError(message);
            onFinished(t(message), "error", false);
        } finally {
            setRunning(false);
            // Every run needs a fresh confirmation that the socket is empty.
            setConfirmed(false);
        }
    }

    return (
        <WorkspaceDialog
            titleId="diagnostics-title"
            className="dialog diagnostics-dialog"
            onClose={() => {
                if (!running) onClose();
            }}
        >
            <div className="dialog-heading">
                <h2 id="diagnostics-title">{t("selfTest.diagnostics")}</h2>
                <button
                    type="button"
                    className="icon-button"
                    disabled={running}
                    onClick={onClose}
                    aria-label={t("operations.close")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <section aria-labelledby="diagnostics-programmer">
                <h3 id="diagnostics-programmer">{t("selfTest.programmer")}</h3>
                {programmer ? (
                    <dl className="diagnostics-facts">
                        <dt>{t("selfTest.model")}</dt>
                        <dd>{programmer.model}</dd>
                        <dt>{t("selfTest.firmware")}</dt>
                        <dd>
                            {programmer.firmware || "—"}
                            <small>
                                {t(firmwareState(demo, programmer), {
                                    version: testedFirmware,
                                })}
                            </small>
                        </dd>
                    </dl>
                ) : (
                    <p className="self-test-note">
                        {t("selfTest.noProgrammer")}
                    </p>
                )}
                <p className="self-test-note">
                    {t("selfTest.noFirmwareUpdate")}
                </p>
            </section>
            <section aria-labelledby="diagnostics-self-test">
                <h3 id="diagnostics-self-test">{t("selfTest.title")}</h3>
                <p className="self-test-note">{t("selfTest.explanation")}</p>
                <div role="alert" className="notice self-test-warning">
                    <Warning size={18} weight="fill" aria-hidden="true" />
                    <div>
                        <p>
                            <strong>{t("selfTest.emptySocketHeading")}</strong>
                        </p>
                        <p>{t("selfTest.emptySocketWarning")}</p>
                    </div>
                </div>
                <label className="confirmation">
                    <input
                        type="checkbox"
                        checked={confirmed}
                        disabled={running || unavailable !== null}
                        onChange={(event) => setConfirmed(event.target.checked)}
                    />
                    <span>{t("selfTest.confirmEmpty")}</span>
                </label>
                {running && (
                    <div className="self-test-progress">
                        <progress aria-label={t("selfTest.running")} />
                        <span>{t("selfTest.running")}</span>
                    </div>
                )}
                {(error || (blocked && !running)) && (
                    <p className="self-test-error" role="alert">
                        {t(error ?? blocked ?? "")}
                    </p>
                )}
                {report && <SelfTestResults report={report} />}
            </section>
            <div className="dialog-actions">
                <button
                    type="button"
                    className="secondary"
                    disabled={running}
                    onClick={onClose}
                >
                    {t("operations.close")}
                </button>
                <button
                    type="button"
                    className="primary"
                    disabled={!confirmed || running || blocked !== null}
                    onClick={() => void start()}
                >
                    {running ? t("selfTest.testing") : t("selfTest.run")}
                </button>
            </div>
        </WorkspaceDialog>
    );
}
