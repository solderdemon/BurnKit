import type {
    AdditionalRegion,
    ChipDetail,
    JobResult,
} from "../../shared/contracts";
import { hex, size } from "../../shared/format";
import SocketDiagram from "./SocketDiagram";
import "./chips.css";

const regionLabels: Record<AdditionalRegion, string> = {
    dataMemory: "Data memory",
    dataMemory2: "Secondary data memory",
    configuration: "Configuration",
    lockBits: "Lock bits",
};

export default function ChipInspector({
    chip,
    observedId,
    onPlacement,
}: {
    chip: ChipDetail | null;
    observedId: Extract<JobResult, { kind: "chipId" }> | null;
    onPlacement: () => void;
}) {
    return (
        <aside className="inspector" aria-labelledby="inspector-title">
            <h2 id="inspector-title">Chip inspector</h2>
            {chip ? (
                <>
                    <h3 className="selectable">{chip.name}</h3>
                    <p className="inspector-subtitle">
                        {chip.manufacturer || "Manufacturer unknown"}
                    </p>
                    <dl className="selectable">
                        <div>
                            <dt>
                                {chip.fuseCount !== null
                                    ? "Fuse map"
                                    : "Memory"}
                            </dt>
                            <dd>
                                {chip.fuseCount !== null
                                    ? `${chip.fuseCount.toLocaleString()} fuses`
                                    : size(chip.codeMemoryBytes)}
                            </dd>
                        </div>
                        {chip.additionalRegions.length > 0 && (
                            <div>
                                <dt>Unavailable to program</dt>
                                <dd>
                                    {chip.additionalRegions
                                        .map((region) => regionLabels[region])
                                        .join(", ")}
                                </dd>
                            </div>
                        )}
                        <div>
                            <dt>Package pins</dt>
                            <dd>{chip.pinCount || "Unknown"}</dd>
                        </div>
                        <div>
                            <dt>Connection</dt>
                            <dd>ZIF socket</dd>
                        </div>
                        <div>
                            <dt>Expected ID</dt>
                            <dd>
                                {chip.expectedId === null
                                    ? "Not available"
                                    : hex(chip.expectedId, 4)}
                            </dd>
                        </div>
                        {observedId && (
                            <div>
                                <dt>Observed ID</dt>
                                <dd data-match={observedId.matches}>
                                    {hex(observedId.observed, 4)} ·{" "}
                                    {observedId.matches ? "Match" : "Mismatch"}
                                </dd>
                            </div>
                        )}
                        <div>
                            <dt>Adapter</dt>
                            <dd>
                                {chip.placement
                                    ? "None"
                                    : chip.adapterCode || "Not specified"}
                            </dd>
                        </div>
                    </dl>
                    {chip.placement ? (
                        <>
                            <h2>Socket placement</h2>
                            <SocketDiagram
                                placement={chip.placement}
                                badPins={[]}
                                compact
                            />
                            <button
                                type="button"
                                className="secondary"
                                onClick={() => onPlacement()}
                            >
                                Placement details…
                            </button>
                        </>
                    ) : (
                        <p className="notice">
                            Socket placement is unverified for this package.
                        </p>
                    )}
                </>
            ) : (
                <p className="inspector-empty">
                    Select a chip to see its memory, package and socket
                    placement.
                </p>
            )}
        </aside>
    );
}
