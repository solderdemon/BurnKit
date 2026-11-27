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
    onState,
    onScenario,
}: {
    disabled: boolean;
    scenario: DemoResponse;
    onState: (state: DemoState) => void;
    onScenario: (scenario: DemoResponse) => void;
}) {
    return (
        <div className="demo-controls">
            <strong>Demo</strong>
            {states.map(([state, label]) => (
                <button
                    key={state}
                    type="button"
                    disabled={disabled}
                    onClick={() => onState(state)}
                >
                    {label}
                </button>
            ))}
            <select
                aria-label="Demo chip response"
                value={scenario}
                disabled={disabled}
                onChange={(event) =>
                    onScenario(event.target.value as DemoResponse)
                }
            >
                <option value="normal">Used chip</option>
                <option value="blank">Blank chip</option>
                <option value="wrongId">ID mismatch</option>
                <option value="badContact">Missing contact</option>
                <option value="mismatch">Verification mismatch</option>
                <option value="disconnect">USB disconnect</option>
            </select>
        </div>
    );
}
