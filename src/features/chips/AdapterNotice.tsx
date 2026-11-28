import { useTranslation } from "../../shared/i18n";
import type { AdapterGuide } from "../../shared/contracts";
import { adapterAdvice, familyLabels, packageLabel } from "./adapterGuide";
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
                    <strong>
                        {t("chips.adapterRequired", {
                            name: packageLabel(info, t),
                        })}
                    </strong>
                </p>
                <p>{t(familyLabels[info.family])}</p>
                {adapterAdvice(adapter, t).map((line) => (
                    <p key={line}>{line}</p>
                ))}
                {adapter.adapterCode !== 0 && (
                    <p>
                        {t("chips.adapterCode", { code: adapter.adapterCode })}
                    </p>
                )}
                {!placement && info.family !== "inSystem" && (
                    <p>
                        {t(
                            adapter.dipEquivalent
                                ? "chips.adapterPlacementHidden"
                                : "chips.adapterPlacementPending",
                        )}
                    </p>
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
