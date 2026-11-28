import { useState } from "react";
import { size } from "../../shared/format";
import { useTranslation } from "../../shared/i18n";
import { useSpaceButton } from "../../shared/useSpaceButton";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import ProgramLog from "../chip-jobs/ProgramLog";
import { useProgramSound } from "../chip-jobs/useProgramSound";
import SocketDiagram from "../chips/SocketDiagram";
import { sramPlacement } from "./sramCatalog";
import { type SramProfile, sramTests } from "./sramTest";
import type { useSramTest } from "./useSramTest";
import "../chip-jobs/ProgramDialog.css";
import "./SramTestDialog.css";

export default function SramTestDialog({
    profile,
    test,
    demo,
    busy,
    connectionMessage,
    onClose,
}: {
    profile: SramProfile;
    test: ReturnType<typeof useSramTest>;
    demo: boolean;
    busy: boolean;
    connectionMessage: string | null;
    onClose: () => void;
}) {
    const t = useTranslation();
    const { state, status, tests } = test;
    const { enabled, setEnabled, prepareSound } = useProgramSound(state);
    const [saving, setSaving] = useState(false);
    const button = useSpaceButton();
    const running = state === "running";
    const locked = running || saving;
    const actionLabel = t(
        state === "success"
            ? "diagnostics.testNext"
            : state === "error"
              ? "operations.retry"
              : "diagnostics.test",
    );

    return (
        <WorkspaceDialog
            titleId="sram-test-title"
            className="dialog program-dialog"
            onClose={() => !locked && onClose()}
        >
            <header className="program-heading">
                <h2 id="sram-test-title">{profile.part}</h2>
                <p>
                    SRAM · DIP-{profile.pins} ·{" "}
                    {size(profile.bytes, t("buffers.bytes"))}
                </p>
            </header>
            <div className="program-body">
                <fieldset
                    className="program-options sram-options"
                    disabled={locked}
                >
                    <legend>{t("diagnostics.tests")}</legend>
                    {test.available.map((id) => (
                        <label key={id}>
                            <input
                                type="checkbox"
                                checked={tests.includes(id)}
                                onChange={(event) =>
                                    test.toggle(id, event.target.checked)
                                }
                            />
                            <span>
                                {t(sramTests[id].label)}
                                <small>
                                    {t(
                                        id === "memoryCells" &&
                                            test.firmwareCellTest
                                            ? "diagnostics.onDevice"
                                            : sramTests[id].scope,
                                    )}
                                </small>
                            </span>
                        </label>
                    ))}
                    <label className="program-beep">
                        <input
                            type="checkbox"
                            checked={enabled}
                            onChange={(event) =>
                                setEnabled(event.target.checked)
                            }
                        />
                        {t("operations.beep")}
                    </label>
                </fieldset>
                <ProgramLog
                    lines={test.log}
                    state={state}
                    demo={demo}
                    heading={[
                        profile.part,
                        t("diagnostics.sramTest"),
                        status ?? "",
                    ]}
                    saveTitle={t("diagnostics.saveLogTitle")}
                    fileType={t("diagnostics.testLog")}
                    onSaving={setSaving}
                />
                <aside
                    className="program-side"
                    aria-label={t("chips.socketPlacement")}
                >
                    <SocketDiagram
                        placement={sramPlacement(profile)}
                        label={profile.part}
                        badPins={[]}
                        compact
                    />
                </aside>
            </div>
            <footer className="program-footer">
                <div className="program-status" role="status">
                    {status && <strong data-result={state}>{status}</strong>}
                    {running && (
                        <progress
                            aria-label={t("diagnostics.sramTestProgress")}
                            max={100}
                            value={test.progress ?? undefined}
                        />
                    )}
                    {!running && (
                        <span>
                            {t(
                                connectionMessage ??
                                    "diagnostics.runningTestsOverwritesSramData",
                            )}
                        </span>
                    )}
                    <span>
                        {t("diagnostics.testCount", {
                            count: test.count.toLocaleString(),
                        })}
                    </span>
                </div>
                <div className="program-actions">
                    <button
                        type="button"
                        className="secondary"
                        disabled={locked}
                        onClick={onClose}
                    >
                        {t("operations.close")}
                    </button>
                    <button
                        ref={button}
                        type="button"
                        className="primary"
                        aria-label={actionLabel}
                        aria-keyshortcuts="Space"
                        disabled={
                            locked ||
                            busy ||
                            !tests.length ||
                            connectionMessage !== null
                        }
                        onClick={() => {
                            prepareSound();
                            void test.run();
                        }}
                    >
                        {actionLabel}
                        <kbd>{t("app.spaceKey")}</kbd>
                    </button>
                </div>
            </footer>
        </WorkspaceDialog>
    );
}
