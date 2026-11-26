import { CaretLeft, CaretRight } from "@phosphor-icons/react";
import type { ChipDetail, JobResult } from "../../shared/contracts";
import { hex, size } from "../../shared/format";

export default function ChipInspector({
    chip,
    observedId,
    open,
    onOpenChange,
    onPlacement,
}: {
    chip: ChipDetail | null;
    observedId: Extract<JobResult, { kind: "chipId" }> | null;
    open: boolean;
    onOpenChange: (open: boolean) => void;
    onPlacement: () => void;
}) {
    return (
        <>
            {open && (
                <aside className="inspector" aria-labelledby="inspector-title">
                    <div className="section-bar">
                        <h2 id="inspector-title">Chip inspector</h2>
                        <button
                            className="icon-button"
                            type="button"
                            onClick={() => onOpenChange(false)}
                            aria-label="Collapse inspector"
                        >
                            <CaretRight size={22} aria-hidden="true" />
                        </button>
                    </div>
                    {chip ? (
                        <>
                            <h3>{chip.name}</h3>
                            <p className="muted">
                                {chip.manufacturer || "Manufacturer unknown"}
                            </p>
                            <dl>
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
                                        <dd>
                                            {hex(observedId.observed, 4)} ·{" "}
                                            {observedId.matches
                                                ? "Match"
                                                : "Mismatch"}
                                        </dd>
                                    </div>
                                )}
                                <div>
                                    <dt>Adapter</dt>
                                    <dd>
                                        {chip.placement
                                            ? "None"
                                            : chip.adapterCode ||
                                              "Not specified"}
                                    </dd>
                                </div>
                            </dl>
                            {chip.placement ? (
                                <button
                                    type="button"
                                    className="secondary"
                                    onClick={() => onPlacement()}
                                >
                                    Socket placement…
                                </button>
                            ) : (
                                <p className="notice">
                                    Socket placement is unverified for this
                                    package.
                                </p>
                            )}
                        </>
                    ) : (
                        <p className="muted inspector-empty">
                            Select an exact catalog entry to see its memory and
                            package details.
                        </p>
                    )}
                </aside>
            )}
            {!open && (
                <button
                    className="expand-inspector"
                    type="button"
                    onClick={() => onOpenChange(true)}
                >
                    <CaretLeft aria-hidden="true" /> Inspector
                </button>
            )}
        </>
    );
}
