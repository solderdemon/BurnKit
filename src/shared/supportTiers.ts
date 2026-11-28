import tierData from "../../src-tauri/src/support/tiers.json";
import type { SupportSummary, SupportTier } from "./contracts";

// The backend's default model profile, used until a programmer reports its model.
export const defaultModel = "T48";

const unavailable: SupportSummary = { tier: "unavailable", evidence: null };

// The backend resolves the tier of catalog chips. Entries the app lists
// itself (SRAM test profiles, the demo catalog) read the same rules here,
// by exact catalog part only.
export function partSupport(
    model: string,
    part: string,
    operation: string,
): SupportSummary {
    const rule = tierData.rules.find(
        (rule) =>
            rule.model === model &&
            rule.match.part === part &&
            rule.operations.includes(operation),
    );
    return rule
        ? {
              tier: rule.tier as SupportTier,
              evidence: rule.evidence ?? null,
          }
        : unavailable;
}
