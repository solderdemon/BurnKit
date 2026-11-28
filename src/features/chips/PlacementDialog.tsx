import { useTranslation } from "../../shared/i18n";
import { X } from "@phosphor-icons/react";
import type { ChipDetail, ZifPlacement } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import SocketDiagram from "./SocketDiagram";
import "./chips.css";

export default function PlacementDialog({
    chip,
    placementIssue,
    onClose,
}: {
    chip: ChipDetail & { placement: ZifPlacement };
    placementIssue?: { message: string; badPins: number[] };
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
                <p role="alert" className="notice">
                    {t(placementIssue.message)}
                </p>
            )}
            <SocketDiagram
                placement={chip.placement}
                badPins={placementIssue?.badPins ?? []}
            />
        </WorkspaceDialog>
    );
}
