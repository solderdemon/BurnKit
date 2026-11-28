import { useTranslation } from "../../shared/i18n";
import { X } from "@phosphor-icons/react";
import type { ChipDetail, ZifPlacement } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import SocketDiagram from "./SocketDiagram";
import "./chips.css";

/** Why the placement dialog opened: a message, and the chip pins to mark. */
export interface PlacementIssue {
    message: string;
    /** A practical next step, such as reseating the chip. */
    hint?: string;
    badPins: number[];
    /** How the diagram names `badPins`; pins without contact by default. */
    badPinsLabel?: string;
}

export default function PlacementDialog({
    chip,
    placementIssue,
    onClose,
}: {
    chip: ChipDetail & { placement: ZifPlacement };
    placementIssue?: PlacementIssue;
    onClose: () => void;
}) {
    const t = useTranslation();
    return (
        <WorkspaceDialog titleId="placement-title" onClose={() => onClose()}>
            <div className="dialog-heading">
                <h2 id="placement-title">
                    {t("chips.modelSocketPlacement", {
                        model: chip.programmerModel,
                    })}
                </h2>
                <button
                    type="button"
                    className="icon-button"
                    onClick={() => onClose()}
                    aria-label={t("chips.closeSocketPlacement")}
                >
                    <X size={16} aria-hidden="true" />
                </button>
            </div>
            <p className="muted">
                {chip.name} · DIP-{chip.pinCount}
            </p>
            {placementIssue && (
                <div role="alert" className="notice placement-notice">
                    <p>{t(placementIssue.message)}</p>
                    {placementIssue.hint && <p>{placementIssue.hint}</p>}
                </div>
            )}
            <SocketDiagram
                placement={chip.placement}
                badPins={placementIssue?.badPins ?? []}
                badPinsLabel={placementIssue?.badPinsLabel}
            />
        </WorkspaceDialog>
    );
}
