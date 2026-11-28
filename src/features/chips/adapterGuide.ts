import type {
    AdapterGuide,
    PackageFamily,
    PackageInfo,
} from "../../shared/contracts";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

export const familyLabels: Record<PackageFamily, string> = {
    dip: "chips.familyDip",
    smallOutline: "chips.familySmallOutline",
    tsop: "chips.familyTsop",
    plcc: "chips.familyPlcc",
    leadless: "chips.familyLeadless",
    qfp: "chips.familyQfp",
    bga: "chips.familyBga",
    inSystem: "chips.familyInSystem",
    unknown: "chips.familyUnknown",
};

/** "SOP-8, 208 mil" from the catalog's "SOP8-208MIL"; the raw suffix when unread. */
export function packageLabel(info: PackageInfo, t: Translate) {
    if (!info.name || info.pins === null)
        return info.catalog || t("chips.noPackageName");
    const width = info.widthMil
        ? `, ${t("chips.widthMil", { mil: info.widthMil })}`
        : "";
    const note = info.note ? ` ${info.note}` : "";
    return `${info.name}-${info.pins}${width}${note}`;
}

/** What to put in the socket. */
export function adapterAdvice(guide: AdapterGuide, t: Translate) {
    const info = guide.package;
    const label = packageLabel(info, t);
    if (info.family === "inSystem") return [t("chips.adviceInSystem")];
    if (guide.dipEquivalent) {
        const { name, pins } = guide.dipEquivalent;
        return [
            t("chips.adviceDip", { package: label, pins }),
            ...(info.family === "smallOutline" && pins === 8
                ? [t("chips.adviceClip")]
                : []),
            t("chips.adviceDipWhy", { name, pins }),
        ];
    }
    if (info.family === "unknown")
        return [t("chips.adviceUnknown", { package: label })];
    return [t("chips.adviceAdapter", { package: label })];
}
