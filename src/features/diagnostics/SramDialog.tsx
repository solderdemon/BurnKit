import { CaretRight, X } from "@phosphor-icons/react";
import { useState } from "react";
import { hex } from "../../shared/format";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import ChipPicker from "../chips/ChipPicker";
import profiles from "./sramProfiles.json";
import {
    hasFirmwareCellTest,
    type SramProfile,
    type SramReport,
    type SramTest,
    sramTestOrder,
    sramTests,
} from "./sramTest";
import "./SramDialog.css";

const sramEntries = profiles.map((profile) => ({
    name: `${profile.part}@DIP-${profile.pins}`,
    manufacturer: "Alliance Memory",
    profile,
}));

function differingBits(expected: number, actual: number) {
    return Array.from({ length: 8 }, (_, bit) => bit)
        .filter((bit) => ((expected ^ actual) & (1 << bit)) !== 0)
        .map((bit) => `D${bit}`)
        .join(", ");
}

export default function SramDialog({
    busy,
    connectionMessage,
    firmware,
    onClose,
    onTest,
}: {
    busy: boolean;
    connectionMessage: string | null;
    firmware: string | undefined;
    onClose: () => void;
    onTest: (
        profile: SramProfile,
        tests: SramTest[],
        progress: (percent: number | null) => void,
    ) => Promise<SramReport>;
}) {
    const [entry, setEntry] = useState<(typeof sramEntries)[number] | null>(
        null,
    );
    const [pickerOpen, setPickerOpen] = useState(true);
    const [selected, setSelected] = useState<SramTest[]>([
        "dataBus",
        "addressBus",
    ]);
    const [progress, setProgress] = useState<number | null>();
    const [report, setReport] = useState<SramReport | null>(null);
    const [error, setError] = useState<string | null>(null);

    if (pickerOpen || !entry) {
        return (
            <ChipPicker
                open
                entries={sramEntries}
                selectedName={entry?.name}
                onSelectEntry={({ name }) => {
                    const next = sramEntries.find(
                        (option) => option.name === name,
                    );
                    if (!next) return;
                    if (entry !== next) {
                        setReport(null);
                        setError(null);
                    }
                    setEntry(next);
                    setPickerOpen(false);
                }}
                onClose={() => {
                    if (entry) setPickerOpen(false);
                    else onClose();
                }}
            />
        );
    }
    const { profile } = entry;
    const firmwareCellTest = hasFirmwareCellTest(profile, firmware);
    const available = sramTestOrder.filter(
        (id) => id !== "patternScan" || firmwareCellTest,
    );
    const testsToRun = available.filter((id) => selected.includes(id));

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
        <WorkspaceDialog
            titleId="sram-title"
            className="dialog sram-dialog"
            onClose={() => {
                if (!busy) onClose();
            }}
        >
            <div className="dialog-heading">
                <h2 id="sram-title">SRAM Test</h2>
                <button
                    type="button"
                    className="icon-button"
                    disabled={busy}
                    onClick={onClose}
                    aria-label="Close SRAM testing"
                >
                    <X size={18} aria-hidden="true" />
                </button>
            </div>
            <button
                type="button"
                className="sram-chip"
                aria-label={`Change chip, ${profile.part}`}
                aria-haspopup="dialog"
                disabled={busy}
                onClick={() => setPickerOpen(true)}
            >
                <strong>{profile.part}</strong>
                <span>
                    DIP-{profile.pins} · {profile.bytes / 1024} KiB
                </span>
                <CaretRight size={14} aria-hidden="true" />
            </button>
            <p className="sram-placement">
                T48 ZIF · Pin 1 at the USB end · {20 - profile.pins / 2} rows
                free by the lever
            </p>

            <fieldset className="sram-tests" disabled={busy}>
                <legend>Tests</legend>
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
                                <span>{sramTests[id].label}</span>
                                <small aria-live="polite" data-result={status}>
                                    {status ?? scope}
                                </small>
                            </label>
                            {result?.failures.map((failure) => {
                                if (failure.kind === "memoryCell") {
                                    return (
                                        <p className="sram-mismatch" key={id}>
                                            Cell failed at{" "}
                                            {hex(failure.address, 6)}
                                        </p>
                                    );
                                }
                                const { pattern, mismatch } = failure;
                                return (
                                    <p
                                        className="sram-mismatch"
                                        key={pattern ?? id}
                                    >
                                        {pattern && `${pattern} · `}
                                        {hex(mismatch.address, 6)} · Expected{" "}
                                        {hex(mismatch.expected, 2)}, read{" "}
                                        {hex(mismatch.actual, 2)}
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
                    {connectionMessage ?? "Overwrites SRAM data."}
                </span>
                <button
                    type="button"
                    className="primary"
                    disabled={busy || !testsToRun.length || !!connectionMessage}
                    onClick={() => void test()}
                >
                    {progress === undefined ? "Run tests" : "Testing…"}
                </button>
            </footer>
            {progress !== undefined && (
                <div className="sram-progress">
                    <progress
                        aria-label="SRAM test progress"
                        max={100}
                        value={progress ?? undefined}
                    />
                    {progress !== null && <span>{progress}%</span>}
                </div>
            )}
            {error && (
                <p className="sram-error" role="alert">
                    <strong>Test interrupted.</strong> {error}
                </p>
            )}
        </WorkspaceDialog>
    );
}
