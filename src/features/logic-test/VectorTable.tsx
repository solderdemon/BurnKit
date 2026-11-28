import { useMemo } from "react";
import type {
    LogicDetail,
    LogicExpected,
    LogicObserved,
    LogicReport,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import { expectedLabels, observedLabels } from "./logicTest";

const expectedSymbols: Record<LogicExpected, string> = {
    low: "L",
    high: "H",
    highZ: "Z",
};
const observedSymbols: Record<LogicObserved, string> = {
    low: "L",
    high: "H",
    floating: "Z",
    inverted: "↕",
};

/** Every vector by chip pin, with the pins that differed in the last test. */
export default function VectorTable({
    logic,
    report,
}: {
    logic: LogicDetail;
    report: LogicReport | null;
}) {
    const t = useTranslation();
    const rows = useMemo(
        () => logic.vectors.map((vector) => vector.split(" ")),
        [logic.vectors],
    );
    const pins = rows[0]?.map((_, index) => index + 1) ?? [];
    const failing = useMemo(
        () =>
            new Map(
                report?.failingVectors.map(({ vector, pins }) => [
                    vector,
                    new Map(pins.map((pin) => [pin.pin, pin])),
                ]),
            ),
        [report],
    );
    const failingPins = new Set(report?.failingPins);

    return (
        <table className="logic-table selectable">
            <thead>
                <tr>
                    <th scope="col">{t("logic.vector")}</th>
                    {pins.map((pin) => (
                        <th
                            key={pin}
                            scope="col"
                            data-failed={failingPins.has(pin) || undefined}
                        >
                            {pin}
                        </th>
                    ))}
                </tr>
            </thead>
            <tbody>
                {rows.map((states, vector) => {
                    const failed = failing.get(vector);
                    const result = report && (failed ? "failed" : "passed");
                    return (
                        // biome-ignore lint/suspicious/noArrayIndexKey: A vector is its position.
                        <tr key={vector}>
                            <th scope="row" data-result={result}>
                                <span aria-hidden="true">
                                    {result === "failed" ? "✕" : result && "✓"}
                                </span>
                                {String(vector).padStart(2, "0")}
                            </th>
                            {states.map((state, index) => {
                                const pin = index + 1;
                                const wrong = failed?.get(pin);
                                return (
                                    <td
                                        key={pin}
                                        data-state={state}
                                        data-failed={!!wrong || undefined}
                                        aria-description={
                                            wrong &&
                                            t("logic.mismatch", {
                                                pin: wrong.pin,
                                                socket: wrong.socketPin ?? "—",
                                                expected: t(
                                                    expectedLabels[
                                                        wrong.expected
                                                    ],
                                                ),
                                                observed: t(
                                                    observedLabels[
                                                        wrong.observed
                                                    ],
                                                ),
                                            })
                                        }
                                        data-tooltip={
                                            wrong &&
                                            t("logic.mismatch", {
                                                pin: wrong.pin,
                                                socket: wrong.socketPin ?? "—",
                                                expected: t(
                                                    expectedLabels[
                                                        wrong.expected
                                                    ],
                                                ),
                                                observed: t(
                                                    observedLabels[
                                                        wrong.observed
                                                    ],
                                                ),
                                            })
                                        }
                                    >
                                        {wrong
                                            ? `${expectedSymbols[wrong.expected]}→${observedSymbols[wrong.observed]}`
                                            : state}
                                    </td>
                                );
                            })}
                        </tr>
                    );
                })}
            </tbody>
        </table>
    );
}
