import { useTranslation } from "../../shared/i18n";
import type {
    ChipDetail,
    LogicDetail,
    LogicReport,
} from "../../shared/contracts";
import { useSpaceToRun } from "./useSpaceToRun";
import VectorTable from "./VectorTable";
import "./LogicWorkspace.css";

/** A logic IC: its test vectors, and the last result marked in them. */
export default function LogicWorkspace({
    chip,
    logic,
    report,
    running,
    blockedReason,
    onRun,
}: {
    chip: ChipDetail;
    logic: LogicDetail;
    report: LogicReport | null;
    running: boolean;
    blockedReason: string | null;
    onRun: () => void;
}) {
    const t = useTranslation();
    useSpaceToRun(running || blockedReason !== null, onRun);
    return (
        <section className="logic" aria-labelledby="logic-title">
            <header className="logic-heading">
                <h2 id="logic-title" className="selectable">
                    {chip.name}
                </h2>
                <span>
                    {t("logic.headingDetails", {
                        pins: chip.pinCount,
                        vectors: logic.vectorCount,
                        supply: logic.supply ?? "?",
                        supplyPins: logic.supplyPins.join(", ") || "—",
                        groundPins: logic.groundPins.join(", ") || "—",
                    })}
                </span>
            </header>
            <p className="logic-status" role="status">
                {running ? (
                    t("logic.testing")
                ) : report ? (
                    <>
                        <strong data-passed={report.passed}>
                            {t(report.passed ? "logic.passed" : "logic.failed")}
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
                    </>
                ) : (
                    t(blockedReason ?? "logic.notTested")
                )}
            </p>
            <section
                className="logic-vectors"
                aria-label={t("logic.testVectors")}
                // biome-ignore lint/a11y/noNoninteractiveTabindex: The table scrolls with the keyboard.
                tabIndex={0}
            >
                <VectorTable logic={logic} report={report} />
            </section>
            <p className="logic-key">{t("logic.key")}</p>
        </section>
    );
}
