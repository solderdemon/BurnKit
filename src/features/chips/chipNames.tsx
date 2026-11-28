import { useTranslation } from "../../shared/i18n";
import type { ChipIdentity } from "../../shared/contracts";

export function chipNameParts(fullName: string) {
    const packageStart = fullName.indexOf("@");
    const packageName =
        packageStart < 0 ? "" : fullName.slice(packageStart + 1).trim();
    const name = (
        packageStart < 0 ? fullName : fullName.slice(0, packageStart)
    ).trim();
    const prefix = name.match(/^(?:\([^()]+\)\s*)+/)?.[0] ?? "";
    const suffix =
        name.slice(prefix.length).match(/(?:\s*\([^()]+\))+$/)?.[0] ?? "";
    const partNumber = name
        .slice(prefix.length, name.length - suffix.length)
        .trim();
    if (!partNumber)
        return { partNumber: fullName, packageName: "", variants: [] };
    const variants = [...`${suffix}${prefix}`.matchAll(/\(([^()]+)\)/g)].map(
        ([, variant]) => variant.trim(),
    );
    return { partNumber, packageName, variants };
}

// Part number and maker on the left, package in its own aligned column.
// A note, such as why the entry cannot run, sits under the maker.
export function ChipResultLabel({
    entry,
    note,
}: {
    entry: ChipIdentity;
    note?: string;
}) {
    const t = useTranslation();
    const { partNumber, packageName, variants } = chipNameParts(entry.name);
    const metadata = [
        entry.manufacturer || t("chips.manufacturerUnknown"),
        ...variants,
    ]
        .filter(Boolean)
        .join(" · ");

    return (
        <>
            <span className="chip-result-label">
                <strong>{partNumber}</strong>
                <span>{metadata}</span>
                {note && <span className="chip-result-note">{note}</span>}
            </span>
            <span className="chip-result-package">{packageName}</span>
        </>
    );
}
