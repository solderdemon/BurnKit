import { useTranslation } from "../shared/i18n";
import type { DemoImage } from "../features/buffers/bufferClient";
import type { DemoResponse } from "../features/chip-jobs/chipJobs";

export type DemoState = "disconnected" | "ready" | "running" | "failed";

const states: [DemoState, string][] = [
    ["disconnected", "Disconnected"],
    ["ready", "Ready"],
    ["running", "Running"],
    ["failed", "Failed"],
];

export default function DemoControls({
    disabled,
    scenario,
    image,
    onState,
    onScenario,
    onImage,
    onWelcome,
}: {
    disabled: boolean;
    scenario: DemoResponse;
    image: DemoImage;
    onState: (state: DemoState) => void;
    onScenario: (scenario: DemoResponse) => void;
    onImage: (image: DemoImage) => void;
    /** Shows the first-launch notice, which demo mode otherwise skips. */
    onWelcome: () => void;
}) {
    const t = useTranslation();
    return (
        <div className="demo-controls">
            <strong>{t("app.demoLabel")}</strong>
            {states.map(([state, label]) => (
                <button
                    key={state}
                    type="button"
                    disabled={disabled}
                    onClick={() => onState(state)}
                >
                    {t(label)}
                </button>
            ))}
            <select
                aria-label={t("app.demoChipResponse")}
                value={scenario}
                disabled={disabled}
                onChange={(event) =>
                    onScenario(event.target.value as DemoResponse)
                }
            >
                <option value="normal">{t("app.usedChip")}</option>
                <option value="blank">{t("app.blankChip")}</option>
                <option value="wrongId">{t("app.idMismatch")}</option>
                <option value="badContact">{t("app.missingContact")}</option>
                <option value="emptySocket">{t("app.emptySocket")}</option>
                <option value="mismatch">
                    {t("app.verificationMismatch")}
                </option>
                <option value="unstable">{t("app.unstableRead")}</option>
                <option value="logicFail">{t("app.failingLogicIc")}</option>
                <option value="selfTestFail">{t("app.failingSelfTest")}</option>
                <option value="disconnect">{t("app.usbDisconnect")}</option>
            </select>
            <select
                aria-label={t("app.demoImage")}
                value={image}
                disabled={disabled}
                onChange={(event) => onImage(event.target.value as DemoImage)}
            >
                <option value="bin">{t("app.demoRawBin")}</option>
                <option value="basedHex">{t("app.demoBasedHex")}</option>
            </select>
            <button type="button" disabled={disabled} onClick={onWelcome}>
                {t("welcome.demoNotice")}
            </button>
        </div>
    );
}
