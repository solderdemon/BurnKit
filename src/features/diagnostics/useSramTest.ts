import { useState } from "react";
import { hex } from "../../shared/format";
import { useTranslation } from "../../shared/i18n";
import {
    hasFirmwareCellTest,
    type SramProfile,
    type SramReport,
    type SramTest,
    sramTestOrder,
    sramTests,
} from "./sramTest";

export type RunSramTest = (
    profile: SramProfile,
    tests: SramTest[],
    progress: (percent: number | null) => void,
) => Promise<SramReport>;

function differingBits(expected: number, actual: number) {
    return Array.from({ length: 8 }, (_, bit) => bit)
        .filter((bit) => ((expected ^ actual) & (1 << bit)) !== 0)
        .map((bit) => `D${bit}`)
        .join(", ");
}

/** The test choice, log, and result of one SRAM; they outlive its dialog. */
export function useSramTest(
    profile: SramProfile,
    firmware: string | undefined,
    onTest: RunSramTest,
) {
    const t = useTranslation();
    const [selected, setSelected] = useState<SramTest[]>([
        "dataBus",
        "addressBus",
    ]);
    const [progress, setProgress] = useState<number | null>(null);
    const [state, setState] = useState<"running" | "success" | "error">();
    const [status, setStatus] = useState<string | null>(null);
    const [log, setLog] = useState<string[]>([]);
    const [count, setCount] = useState(0);
    const firmwareCellTest = hasFirmwareCellTest(profile, firmware);
    const available = sramTestOrder.filter(
        (id) => id !== "patternScan" || firmwareCellTest,
    );
    const tests = available.filter((id) => selected.includes(id));

    function reportLines(report: SramReport) {
        return report.tests.flatMap(({ test, failures }) => [
            `${t(sramTests[test].label)}: ${t(failures.length ? "app.failed" : "diagnostics.passed")}`,
            ...failures.map((failure) => {
                if (failure.kind === "memoryCell")
                    return `  ${t("diagnostics.cellFailedAt", { address: hex(failure.address, 6) })}`;
                const { address, expected, actual } = failure.mismatch;
                const bits =
                    test === "addressBus"
                        ? ""
                        : ` · ${differingBits(expected, actual)}`;
                const detail = t("diagnostics.expectedRead", {
                    expected: hex(expected, 2),
                    actual: hex(actual, 2),
                });
                return `  ${failure.pattern ? `${failure.pattern} · ` : ""}${hex(address, 6)} · ${detail}${bits}`;
            }),
        ]);
    }

    async function run() {
        const started = performance.now();
        const first = t("diagnostics.runningSelectedTests", {
            part: profile.part,
        });
        setState("running");
        setStatus(t("diagnostics.testing"));
        setProgress(0);
        setLog([first]);
        try {
            const report = await onTest(profile, tests, setProgress);
            const passed = report.tests.every(
                ({ failures }) => failures.length === 0,
            );
            const verdict = t(passed ? "diagnostics.passed" : "app.failed");
            const seconds = (performance.now() - started) / 1000;
            setLog([
                first,
                ...reportLines(report),
                `${verdict} · ${t("diagnostics.seconds", { seconds: seconds.toFixed(1) })}`,
            ]);
            setStatus(verdict);
            setCount((done) => done + 1);
            setState(passed ? "success" : "error");
        } catch (reason) {
            const message = t(
                reason instanceof Error ? reason.message : String(reason),
            );
            setLog([first, `${t("diagnostics.testInterrupted")} ${message}`]);
            setStatus(t("diagnostics.testInterrupted"));
            setState("error");
        }
    }

    return {
        available,
        tests,
        firmwareCellTest,
        toggle: (id: SramTest, on: boolean) =>
            setSelected((ids) =>
                on ? [...ids, id] : ids.filter((test) => test !== id),
            ),
        progress,
        state,
        status,
        log,
        count,
        run,
    };
}
