import type { ReactNode } from "react";
import { useTranslation } from "../../shared/i18n";
import type {
    AdditionalRegion,
    ChipDetail,
    JobResult,
} from "../../shared/contracts";
import { hex, size } from "../../shared/format";
import AdapterNotice from "./AdapterNotice";
import { packageLabel } from "./adapterGuide";
import SocketDiagram from "./SocketDiagram";
import SupportBadge, { useSupportNote } from "./SupportBadge";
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
    children,
}: {
    chip: ChipDetail | null;
    observedId: Extract<JobResult, { kind: "chipId" }> | null;
    onPlacement: () => void;
    /** Further panels shown below the chip, such as the byte inspector. */
    children?: ReactNode;
}) {
    const t = useTranslation();
    const supportNote = useSupportNote();
    return (
        <aside className="inspector" aria-labelledby="inspector-title">
            <h2 id="inspector-title">{t("app.chipInspector")}</h2>
            {chip ? (
                <>
                    <h3 className="selectable">{chip.name}</h3>
                    <p className="inspector-subtitle">
                        {chip.manufacturer || t("chips.manufacturerUnknown")}
                    </p>
                    <div className="inspector-support">
                        <SupportBadge support={chip.support} />
                        <p>
                            {supportNote(
                                chip.support,
                                chip.programmerModel,
                                chip.capabilities.read.reason,
                            )}
                        </p>
                    </div>
                    <dl className="selectable">
                        {chip.logic ? (
                            <>
                                <div>
                                    <dt>{t("logic.testVectors")}</dt>
                                    <dd>{chip.logic.vectorCount}</dd>
                                </div>
                                <div>
                                    <dt>{t("logic.supply")}</dt>
                                    <dd>
                                        {t("logic.supplyPins", {
                                            supply: chip.logic.supply ?? "?",
                                            supplyPins:
                                                chip.logic.supplyPins.join(
                                                    ", ",
                                                ) || "—",
                                            groundPins:
                                                chip.logic.groundPins.join(
                                                    ", ",
                                                ) || "—",
                                        })}
                                    </dd>
                                </div>
                            </>
                        ) : (
                            <div>
                                <dt>
                                    {chip.fuseCount !== null
                                        ? t("chips.fuseMap")
                                        : t("chips.memory")}
                                </dt>
                                <dd>
                                    {chip.fuseCount !== null
                                        ? `${chip.fuseCount.toLocaleString()} ${t("buffers.fuses")}`
                                        : size(
                                              chip.codeMemoryBytes,
                                              t("buffers.bytes"),
                                          )}
                                </dd>
                            </div>
                        )}
                        {chip.additionalRegions.length > 0 && (
                            <div>
                                <dt>{t("chips.unavailableToProgram")}</dt>
                                <dd>
                                    {chip.additionalRegions
                                        .map((region) =>
                                            t(regionLabels[region]),
                                        )
                                        .join(", ")}
                                </dd>
                            </div>
                        )}
                        <div>
                            <dt>{t("chips.packagePins")}</dt>
                            <dd>{chip.pinCount || t("chips.unknown")}</dd>
                        </div>
                        <div>
                            <dt>{t("chips.connection")}</dt>
                            <dd>{t("chips.zifSocket")}</dd>
                        </div>
                        {!chip.logic && (
                            <div>
                                <dt>{t("chips.expectedId")}</dt>
                                <dd>
                                    {chip.expectedId === null
                                        ? t("chips.notAvailable")
                                        : hex(chip.expectedId, 4)}
                                </dd>
                            </div>
                        )}
                        {observedId && (
                            <div>
                                <dt>{t("chips.observedId")}</dt>
                                <dd data-match={observedId.matches}>
                                    {hex(observedId.observed, 4)} ·{" "}
                                    {observedId.matches
                                        ? t("chips.match")
                                        : t("chips.mismatch")}
                                </dd>
                            </div>
                        )}
                        <div>
                            <dt>{t("chips.adapter")}</dt>
                            <dd>
                                {(chip.adapter &&
                                    packageLabel(chip.adapter.package, t)) ??
                                    (chip.placement
                                        ? t("chips.none")
                                        : chip.adapterCode ||
                                          t("chips.notSpecified"))}
                            </dd>
                        </div>
                    </dl>
                    {chip.placement ? (
                        <>
                            <h2>{t("chips.socketPlacement")}</h2>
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
                                {t("chips.placementDetails")}
                            </button>
                        </>
                    ) : chip.adapter ? (
                        <>
                            <h2>{t("chips.socketPlacement")}</h2>
                            <AdapterNotice adapter={chip.adapter} compact />
                        </>
                    ) : (
                        <p className="notice">
                            {t(
                                "Socket placement is unverified for this package.",
                            )}
                        </p>
                    )}
                </>
            ) : (
                <p className="inspector-empty">
                    {t(
                        "Select a chip to see its memory, package and socket placement.",
                    )}
                </p>
            )}
            {children}
        </aside>
    );
}
