import { MagnifyingGlass, Play } from "@phosphor-icons/react";
import { useTranslation } from "../../shared/i18n";
import type {
    ChipDetail,
    LogicDetail,
    LogicReport,
} from "../../shared/contracts";
import SocketDiagram from "../chips/SocketDiagram";
import { expectedLabels, failingPinsLabel, observedLabels } from "./logicTest";
import { useSpaceToRun } from "./useSpaceToRun";
import "./LogicWorkspace.css";

/** A logic IC: its test, the last result per vector and pin, and the socket. */
export default function LogicWorkspace({
    chip,
    logic,
    report,
    running,
    blockedReason,
    onRun,
    onAutoFind,
    onShowPins,
}: {
    chip: ChipDetail;
    logic: LogicDetail;
    report: LogicReport | null;
    running: boolean;
    blockedReason: string | null;
    onRun: () => void;
    onAutoFind: () => void;
    onShowPins: () => void;
}) {
    const t = useTranslation();
    useSpaceToRun(running || blockedReason !== null, onRun);
    return (
        <section className="logic" aria-labelledby="logic-title">
            <div className="logic-panel">
                <header className="logic-heading">
                    <h2 id="logic-title" className="selectable">
                        {chip.name}
                    </h2>
                    <p>
                        {t("logic.headingDetails", {
                            pins: chip.pinCount,
                            vectors: logic.vectorCount,
                            supply: logic.supply ?? "?",
                            supplyPins: logic.supplyPins.join(", ") || "—",
                            groundPins: logic.groundPins.join(", ") || "—",
                        })}
                    </p>
                </header>
                <footer className="logic-footer">
                    <button
                        type="button"
                        className="secondary"
                        disabled={running}
                        data-yields-space
                        onClick={onAutoFind}
                    >
                        <MagnifyingGlass size={13} aria-hidden="true" />
                        {t("logic.identifyUnmarked")}
                    </button>
                    <span title={blockedReason ?? t("logic.space")}>
                        <button
                            type="button"
                            className="primary"
                            aria-keyshortcuts="Space"
                            disabled={blockedReason !== null}
                            onClick={onRun}
                        >
                            <Play size={13} weight="fill" aria-hidden="true" />
                            {running ? t("logic.testing") : t("logic.runTest")}
                        </button>
                    </span>
                </footer>
                {blockedReason && !running && (
                    <p className="logic-blocked" role="status">
                        {t(blockedReason)}
                    </p>
                )}
                {report && (
                    <LogicResult report={report} onShowPins={onShowPins} />
                )}
            </div>
            {chip.placement && (
                <aside
                    className="logic-socket"
                    aria-label={t("chips.socketPlacement")}
                >
                    <SocketDiagram
                        placement={chip.placement}
                        badPins={report?.failingPins ?? []}
                        badPinsLabel={failingPinsLabel}
                        compact
                    />
                </aside>
            )}
        </section>
    );
}

function LogicResult({
    report,
    onShowPins,
}: {
    report: LogicReport;
    onShowPins: () => void;
}) {
    const t = useTranslation();
    return (
        <div className="logic-result" aria-live="polite">
            <p className="logic-verdict" data-passed={report.passed}>
                <strong>
                    {report.passed ? t("logic.passed") : t("logic.failed")}
                </strong>{" "}
                {report.passed
                    ? t("logic.passedDetail", {
                          vectors: report.vectorCount,
                          pins: report.checkedPins.join(", "),
                      })
                    : t("logic.failedDetail", {
                          failed: report.failingVectors.length,
                          vectors: report.vectorCount,
                          mismatches: report.mismatchCount,
                      })}
            </p>
            {!report.passed && (
                <>
                    <table className="logic-table selectable">
                        <caption>{t("logic.tableCaption")}</caption>
                        <thead>
                            <tr>
                                <th scope="col">{t("logic.vector")}</th>
                                <th scope="col">{t("logic.pin")}</th>
                                <th scope="col">{t("logic.expected")}</th>
                                <th scope="col">{t("logic.observed")}</th>
                            </tr>
                        </thead>
                        <tbody>
                            {report.failingVectors.flatMap((vector) =>
                                vector.pins.map((pin, index) => (
                                    <tr key={`${vector.vector}-${pin.pin}`}>
                                        {index === 0 && (
                                            <th
                                                scope="row"
                                                rowSpan={vector.pins.length}
                                                title={vector.pattern}
                                            >
                                                {String(vector.vector).padStart(
                                                    2,
                                                    "0",
                                                )}
                                                <small>{vector.pattern}</small>
                                            </th>
                                        )}
                                        <td>
                                            {pin.socketPin === null
                                                ? pin.pin
                                                : t("chips.pinAtSocket", {
                                                      pin: pin.pin,
                                                      socket: pin.socketPin,
                                                  })}
                                        </td>
                                        <td>
                                            {t(expectedLabels[pin.expected])}
                                        </td>
                                        <td data-observed={pin.observed}>
                                            {t(observedLabels[pin.observed])}
                                        </td>
                                    </tr>
                                )),
                            )}
                        </tbody>
                    </table>
                    <button
                        type="button"
                        className="secondary"
                        onClick={onShowPins}
                    >
                        {t("logic.showFailingPins")}
                    </button>
                </>
            )}
        </div>
    );
}
