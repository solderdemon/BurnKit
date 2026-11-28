import type {
    AdapterGuide,
    PackageFamily,
    PackageInfo,
} from "../../shared/contracts";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

/** Package families that need a word beyond the package name. */
const familyNotes: Partial<Record<PackageFamily, string>> = {
    dip: "chips.familyDip",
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
export function adapterName(guide: AdapterGuide, t: Translate) {
    const name = packageLabel(guide.package, t);
    return guide.dipEquivalent
        ? t("chips.adviceDip", {
              package: name,
              pins: guide.dipEquivalent.pins,
          })
        : t("chips.adapterRequired", { name });
}

export function adapterNotes(guide: AdapterGuide, t: Translate) {
    const family = familyNotes[guide.package.family];
    const dip = guide.dipEquivalent;
    return [
        ...(family ? [t(family)] : []),
        ...(dip
            ? [t("chips.adviceDipWhy", { name: dip.name, pins: dip.pins })]
            : []),
    ];
}
