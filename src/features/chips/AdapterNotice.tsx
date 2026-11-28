import { useTranslation } from "../../shared/i18n";

/**
 * Shown instead of the socket diagram for a chip that needs an adapter: the
 * diagram draws direct DIP placement only.
 */
export default function AdapterNotice({ name }: { name: string }) {
    const t = useTranslation();
    return (
        <div className="notice adapter-notice">
            <p>
                <strong>{t("chips.adapterRequired", { name })}</strong>
            </p>
            <p>{t("chips.adapterPlacementPending")}</p>
        </div>
    );
}
