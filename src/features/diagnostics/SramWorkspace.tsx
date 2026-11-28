import { useTranslation } from "../../shared/i18n";
import { Play } from "@phosphor-icons/react";
import { useState } from "react";
import { hex, size } from "../../shared/format";
import SocketDiagram from "../chips/SocketDiagram";
import { sramPlacement } from "./sramCatalog";
import {
    hasFirmwareCellTest,
    type SramProfile,
    type SramReport,
    type SramTest,
    sramTestOrder,
    sramTests,
} from "./sramTest";
import "./SramWorkspace.css";

function differingBits(expected: number, actual: number) {
    return Array.from({ length: 8 }, (_, bit) => bit)
        .filter((bit) => ((expected ^ actual) & (1 << bit)) !== 0)
        .map((bit) => `D${bit}`)
        .join(", ");
}

export default function SramWorkspace({
    profile,
    busy,
    connectionMessage,
    firmware,
    onTest,
}: {
    profile: SramProfile;
    busy: boolean;
    connectionMessage: string | null;
    firmware: string | undefined;
    onTest: (
        profile: SramProfile,
        tests: SramTest[],
        progress: (percent: number | null) => void,
    ) => Promise<SramReport>;
}) {
    const t = useTranslation();
    const [selected, setSelected] = useState<SramTest[]>([
        "dataBus",
        "addressBus",
    ]);
    const [progress, setProgress] = useState<number | null>();
    const [report, setReport] = useState<SramReport | null>(null);
    const [error, setError] = useState<string | null>(null);
    const firmwareCellTest = hasFirmwareCellTest(profile, firmware);
    const available = sramTestOrder.filter(
        (id) => id !== "patternScan" || firmwareCellTest,
    );
    const testsToRun = available.filter((id) => selected.includes(id));
    const running = progress !== undefined;

    async function test() {
        if (!testsToRun.length || busy || connectionMessage) return;
        setReport(null);
        setError(null);
        setProgress(0);
        try {
            setReport(await onTest(profile, testsToRun, setProgress));
        } catch (reason) {
            setError(reason instanceof Error ? reason.message : String(reason));
        } finally {
            setProgress(undefined);
        }
    }

    return (
        <section className="sram" aria-labelledby="sram-title">
            <div className="sram-panel">
                <header className="sram-heading">
                    <h2 id="sram-title" className="selectable">
                        {profile.part}
                    </h2>
                    <p>
                        SRAM · DIP-{profile.pins} ·{" "}
                        {size(profile.bytes, t("buffers.bytes"))}
                    </p>
                </header>

                <fieldset className="sram-tests" disabled={busy}>
                    <legend>{t("diagnostics.tests")}</legend>
                    {available.map((id) => {
                        const scope =
                            id === "memoryCells" && firmwareCellTest
                                ? "On-device"
                                : sramTests[id].scope;
                        const result = report?.tests.find(
                            (entry) => entry.test === id,
                        );
                        const status = result
                            ? result.failures.length
                                ? "Failed"
                                : "Passed"
                            : undefined;
                        return (
                            <div className="sram-test-row" key={id}>
                                <label className="sram-test">
                                    <input
                                        type="checkbox"
                                        checked={selected.includes(id)}
                                        onChange={(event) =>
                                            setSelected(
                                                event.target.checked
                                                    ? [...selected, id]
                                                    : selected.filter(
                                                          (test) => test !== id,
                                                      ),
                                            )
                                        }
                                    />
                                    <span>{t(sramTests[id].label)}</span>
                                    <small
                                        aria-live="polite"
                                        data-result={status}
                                    >
                                        {t(status ?? scope)}
                                    </small>
                                </label>
                                {result?.failures.map((failure, index) => {
                                    const key = `${id}-${index}`;
                                    if (failure.kind === "memoryCell") {
                                        return (
                                            <p
                                                className="sram-mismatch selectable"
                                                key={key}
                                            >
                                                {t(
                                                    "Cell failed at {{address}}",
                                                    {
                                                        address: hex(
                                                            failure.address,
                                                            6,
                                                        ),
                                                    },
                                                )}
                                            </p>
                                        );
                                    }
                                    const { pattern, mismatch } = failure;
                                    return (
                                        <p
                                            className="sram-mismatch selectable"
                                            key={key}
                                        >
                                            {pattern && `${pattern} · `}
                                            {hex(mismatch.address, 6)} ·
                                            {t(
                                                "Expected {{expected}}, read {{actual}}",
                                                {
                                                    expected: hex(
                                                        mismatch.expected,
                                                        2,
                                                    ),
                                                    actual: hex(
                                                        mismatch.actual,
                                                        2,
                                                    ),
                                                },
                                            )}
                                            {id !== "addressBus" &&
                                                ` · ${differingBits(mismatch.expected, mismatch.actual)}`}
                                        </p>
                                    );
                                })}
                            </div>
                        );
                    })}
                </fieldset>

                <footer className="sram-footer">
                    <span role="status">
                        {t(
                            connectionMessage ??
                                "Running tests overwrites SRAM data.",
                        )}
                    </span>
                    <button
                        type="button"
                        className="primary"
                        disabled={
                            busy || !testsToRun.length || !!connectionMessage
                        }
                        onClick={() => void test()}
                    >
                        <Play size={13} weight="fill" aria-hidden="true" />
                        {running
                            ? t("diagnostics.testing")
                            : t("diagnostics.runTests")}
                    </button>
                </footer>
                {running && (
                    <div className="sram-progress">
                        <progress
                            aria-label={t("diagnostics.sramTestProgress")}
                            max={100}
                            value={progress ?? undefined}
                        />
                        {progress !== null && <span>{progress}%</span>}
                    </div>
                )}
                {error && (
                    <p className="sram-error" role="alert">
                        <strong>{t("diagnostics.testInterrupted")}</strong>{" "}
                        {t(error)}
                    </p>
                )}
            </div>
            <aside
                className="sram-socket"
                aria-label={t("chips.socketPlacement")}
            >
                <SocketDiagram
                    placement={sramPlacement(profile)}
                    badPins={[]}
                    compact
                />
            </aside>
        </section>
    );
}
