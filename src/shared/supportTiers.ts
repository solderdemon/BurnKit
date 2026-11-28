import tierData from "../../src-tauri/src/support/tiers.json";
import type { SupportSummary } from "./contracts";

// The backend's default model profile, used until a programmer reports its model.
export const defaultModel = "T48";

const unsupportedModel =
    "Chip operations are not supported on this programmer model yet.";

// The backend resolves the support of catalog chips. Entries the app lists
// itself (SRAM test profiles, the demo catalog) read the same rules here,
// by exact catalog part only; protocol-family rules need the catalog.
export function partSupport(
    model: string,
    part: string,
    operation: string,
): SupportSummary {
    const runs = tierData.rules.some(
        (rule) =>
            rule.model === model &&
            rule.match.part === part &&
            rule.operations.includes(operation),
    );
    return { reason: runs ? null : unsupportedModel };
}
