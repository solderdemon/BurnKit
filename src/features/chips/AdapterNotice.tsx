import { useTranslation } from "../../shared/i18n";
import type { AdapterGuide } from "../../shared/contracts";
import { adapterName, adapterNotes } from "./adapterGuide";
import SocketDiagram from "./SocketDiagram";

/**
 * The guidance for a chip that needs an adapter: the package, the adapter,
 * and where the adapter sits in the socket where the catalog determines it.
 * Where it does not, no placement is drawn.
 */
export default function AdapterNotice({
    adapter,
    compact = false,
}: {
    adapter: AdapterGuide;
    compact?: boolean;
}) {
    const t = useTranslation();
    const info = adapter.package;
    const placement = adapter.dipEquivalent?.placement ?? null;
    return (
        <>
            <div className="notice adapter-notice">
                <p>
                    <strong>{adapterName(adapter, t)}</strong>
                </p>
                {adapterNotes(adapter, t).map((line) => (
                    <p key={line}>{line}</p>
                ))}
                {adapter.adapterCode !== 0 && (
                    <p>
                        {t("chips.adapterCode", { code: adapter.adapterCode })}
                    </p>
                )}
                {!adapter.dipEquivalent && info.family !== "inSystem" && (
                    <p>{t("chips.adapterPlacementPending")}</p>
                )}
            </div>
            {placement && (
                <SocketDiagram
                    placement={placement}
                    badPins={[]}
                    compact={compact}
                    adapter
                />
            )}
        </>
    );
}
