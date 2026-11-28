import { useTranslation } from "../../shared/i18n";
import type { SupportSummary, SupportTier } from "../../shared/contracts";

const tierLabels: Record<SupportTier, string> = {
    verified: "chips.tierVerified",
    experimental: "chips.tierExperimental",
    unavailable: "chips.tierUnavailable",
};

// One-line explanation of a tier, naming the hardware record when there is one.
export function useSupportNote() {
    const t = useTranslation();
    return (support: SupportSummary, model: string, reason = "") =>
        support.tier === "unavailable"
            ? t("chips.viewOnly", { reason: t(reason || support.reason || "") })
            : support.evidence
              ? t("chips.verifiedEvidence", {
                    model,
                    part: support.evidence.part,
                    package: support.evidence.package,
                    firmware: support.evidence.firmware,
                    date: support.evidence.date,
                })
              : support.acknowledgeDestructive
                ? t("chips.familyDefaultNote", { model })
                : t("chips.experimentalNote", { model });
}

export default function SupportBadge({
    support,
    title,
}: {
    support: SupportSummary;
    title?: string;
}) {
    const t = useTranslation();
    return (
        <span className="support-badge" data-tier={support.tier} title={title}>
            {t(tierLabels[support.tier])}
        </span>
    );
}
