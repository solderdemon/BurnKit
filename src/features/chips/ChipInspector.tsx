import type { ReactNode } from "react";
import { useTranslation } from "../../shared/i18n";
import type {
    AdditionalRegion,
    ChipDetail,
    ConnectionMethod,
    JobResult,
} from "../../shared/contracts";
import type { ChipConnection } from "./chipConnection";
import { hex, size } from "../../shared/format";
import AdapterNotice from "./AdapterNotice";
import IcspWiring from "./IcspWiring";
import { packageLabel } from "./adapterGuide";
import type { PlacementIssue } from "./PlacementDialog";
import { chipNameParts } from "./chipNames";
import SocketDiagram from "./SocketDiagram";
import "./chips.css";

const regionLabels: Record<AdditionalRegion, string> = {
    dataMemory: "Data memory",
    dataMemory2: "Secondary data memory",
    configuration: "Configuration",
    lockBits: "Lock bits",
};

// Why the chip cannot run, or, for a memory that can be read, why it
// cannot be written; nothing where everything runs.
function unavailableNote(chip: ChipDetail) {
    if (chip.support.reason)
        return chip.capabilities.read.reason || chip.support.reason;
    const write = chip.capabilities.program;
    return chip.logic || write.available ? null : write.reason;
}

/** The connection of the selected chip, and how to change it. */
export interface ConnectionControl {
    connection: ChipConnection;
    /** No change while a job runs. */
    locked: boolean;
    setMethod: (method: ConnectionMethod) => void;
    setIcspPower: (on: boolean) => void;
}

export default function ChipInspector({
    chip,
    control,
    observedId,
    placementIssue,
    children,
}: {
    /** The chip as the selected connection sees it. */
    chip: ChipDetail | null;
    control: ConnectionControl;
    observedId: Extract<JobResult, { kind: "chipId" }> | null;
    /** Pins that the last job found at fault, to mark on the socket. */
    placementIssue?: PlacementIssue;
    /** Further panels shown below the chip, such as the byte inspector. */
    children?: ReactNode;
}) {
    const t = useTranslation();
    const note = chip && unavailableNote(chip);
    const overIcsp = control.connection.method === "icsp";
    // A chip in the socket that can also be programmed on its board.
    const choice = chip?.icsp && !chip.icsp.inCircuitOnly;
    return (
        <aside className="inspector" aria-labelledby="inspector-title">
            <h2 id="inspector-title">{t("app.chipInspector")}</h2>
            {chip ? (
                <>
                    <h3 className="selectable">{chip.name}</h3>
                    <p className="inspector-subtitle">
                        {chip.manufacturer || t("chips.manufacturerUnknown")}
                    </p>
                    {note && <p className="inspector-support">{t(note)}</p>}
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
                                <dt>{t("chips.notWrittenYet")}</dt>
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
                            <dd>
                                {choice ? (
                                    <select
                                        aria-label={t("chips.connection")}
                                        value={control.connection.method}
                                        disabled={control.locked}
                                        onChange={(event) =>
                                            control.setMethod(
                                                event.target
                                                    .value as ConnectionMethod,
                                            )
                                        }
                                    >
                                        <option value="zif">
                                            {t("chips.zifSocket")}
                                        </option>
                                        <option value="icsp">
                                            {t("icsp.connectionIcsp")}
                                        </option>
                                    </select>
                                ) : overIcsp ? (
                                    t("icsp.connectionIcsp")
                                ) : (
                                    t("chips.zifSocket")
                                )}
                            </dd>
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
                        {chip.clearsWriteProtection && (
                            <div>
                                <dt>{t("chips.writeProtectionLabel")}</dt>
                                <dd>{t("chips.clearedOnWrite")}</dd>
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
                    {overIcsp ? null : chip.placement ? (
                        <>
                            <h2>{t("chips.socketPlacement")}</h2>
                            <SocketDiagram
                                placement={chip.placement}
                                label={chipNameParts(chip.name).partNumber}
                                badPins={placementIssue?.badPins ?? []}
                                badPinsLabel={placementIssue?.badPinsLabel}
                                compact
                            />
                        </>
                    ) : chip.adapter ? (
                        <>
                            <h2>{t("chips.socketPlacement")}</h2>
                            <AdapterNotice adapter={chip.adapter} compact />
                        </>
                    ) : (
                        <p className="notice">
                            {t("Placement unverified for this package.")}
                        </p>
                    )}
                    {chip.icsp && (
                        <IcspWiring
                            guide={chip.icsp}
                            power={
                                overIcsp
                                    ? {
                                          on: control.connection.icspPower,
                                          disabled: control.locked,
                                          onChange: control.setIcspPower,
                                      }
                                    : undefined
                            }
                        />
                    )}
                </>
            ) : (
                <p className="inspector-empty">{t("No chip selected")}</p>
            )}
            {children}
        </aside>
    );
}
