import Select from "../shared/Select";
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

const scenarios: [DemoResponse, string][] = [
    ["normal", "app.usedChip"],
    ["blank", "app.blankChip"],
    ["wrongId", "app.idMismatch"],
    ["badContact", "app.missingContact"],
    ["emptySocket", "app.emptySocket"],
    ["mismatch", "app.verificationMismatch"],
    ["unstable", "app.unstableRead"],
    ["logicFail", "app.failingLogicIc"],
    ["selfTestFail", "app.failingSelfTest"],
    ["disconnect", "app.usbDisconnect"],
];

const images: [DemoImage, string][] = [
    ["bin", "app.demoRawBin"],
    ["basedHex", "app.demoBasedHex"],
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
    /** Shows the first-launch prompts, which demo mode otherwise skips. */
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
            <Select
                aria-label={t("app.demoChipResponse")}
                value={scenario}
                disabled={disabled}
                onChange={onScenario}
                options={scenarios.map(([value, label]) => ({
                    value,
                    label: t(label),
                }))}
            />
            <Select
                aria-label={t("app.demoImage")}
                value={image}
                disabled={disabled}
                onChange={onImage}
                options={images.map(([value, label]) => ({
                    value,
                    label: t(label),
                }))}
            />
            <button type="button" disabled={disabled} onClick={onWelcome}>
                {t("welcome.demoNotice")}
            </button>
        </div>
    );
}
