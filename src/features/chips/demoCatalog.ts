import type {
    AdapterGuide,
    ActionAvailability,
    CatalogEntry,
    ChipDetail,
    SupportSummary,
} from "../../shared/contracts";
import {
    defaultModel as demoModel,
    partSupport,
} from "../../shared/supportTiers";

// Backend reasons, in the backend's wording, so they translate the same way.
const reasons = {
    noChipId: "This chip has no electronic ID.",
    writeProtection:
        "This chip uses write protection, which BurnKit cannot clear yet. Erase and Program are disabled.",
    noErase:
        "This chip has no electrical erase. Erasing and programming it are not supported yet.",
    package: "This package has not been validated for this chip family.",
    nand: "NAND flash needs bad-block handling, which BurnKit does not have yet.",
    mcu: "Microcontrollers need fuse and lock-bit handling, which BurnKit does not have yet.",
    unvalidated: "This chip and operation have not been validated on a T48.",
};

/** A demo part: its catalog facts and what its tier allows. */
interface DemoPart extends Omit<CatalogEntry, "support"> {
    /** Opened by the T48 memory family default, not by an exact-part rule. */
    familyDefault?: boolean;
    unavailableReason?: string;
    bytes: number;
    pins: number;
    adapterPackage?: string;
    /** The DIP version the backend finds for an adapter package. */
    dipEquivalent?: string;
    expectedId?: number;
    /** Why Erase and Program are disabled on an enabled part. */
    noWrite?: string;
    /** A logic IC, opened for its test by the T48 logic rule. */
    logic?: boolean;
}

const parts: DemoPart[] = [
    {
        name: "SST39SF040",
        manufacturer: "Microchip",
        category: "norFlash",
        bytes: 524288,
        pins: 32,
        expectedId: 0xbfb7,
    },
    {
        name: "SST39SF010A",
        manufacturer: "Microchip",
        category: "norFlash",
        familyDefault: true,
        bytes: 131072,
        pins: 32,
        expectedId: 0xbfb5,
    },
    {
        name: "W25Q64FV@SOIC8",
        manufacturer: "Winbond",
        category: "spi",
        familyDefault: true,
        bytes: 8388608,
        pins: 8,
        adapterPackage: "SOIC8",
        dipEquivalent: "W25Q64FV",
        expectedId: 0xef4017,
        noWrite: reasons.writeProtection,
    },
    {
        name: "AT28C256@DIP28",
        manufacturer: "Microchip",
        category: "parallelRom",
        familyDefault: true,
        bytes: 32768,
        pins: 28,
        noWrite: reasons.writeProtection,
    },
    {
        name: "M27C256B@DIP28",
        manufacturer: "ST",
        category: "parallelRom",
        familyDefault: true,
        bytes: 32768,
        pins: 28,
        expectedId: 0x208d,
        noWrite: reasons.noErase,
    },
    {
        name: "AT24C256@SOIC8",
        manufacturer: "Microchip",
        category: "serialEeprom",
        familyDefault: true,
        bytes: 32768,
        pins: 8,
        adapterPackage: "SOIC8",
        dipEquivalent: "AT24C256",
        noWrite: reasons.noErase,
    },
    {
        name: "DS35M1GA(x1+ISP)@SOP16",
        manufacturer: "DOSILICON",
        category: "nand",
        unavailableReason: reasons.nand,
        bytes: 138412032,
        pins: 16,
        adapterPackage: "SOP16",
    },
    {
        name: "ATMEGA328P@DIP28",
        manufacturer: "Microchip",
        category: "mcu",
        unavailableReason: reasons.mcu,
        bytes: 32768,
        pins: 28,
    },
    {
        name: "ATF22V10C@DIP24",
        manufacturer: "Microchip",
        category: "pld",
        unavailableReason: reasons.package,
        bytes: 732,
        pins: 24,
    },
    // The demo socket's 7400 and the catalog parts listed with it.
    ...["7400", "7437", "74132", "7424"].map((name) => ({
        name,
        manufacturer: "Logic Ic",
        category: "logic" as const,
        logic: true,
        bytes: 0,
        pins: 14,
    })),
];

function demoSupport(part: DemoPart): SupportSummary {
    if (part.unavailableReason)
        return {
            tier: "unavailable",
            evidence: null,
            reason: part.unavailableReason,
            acknowledgeDestructive: false,
        };
    if (part.familyDefault || part.logic)
        return {
            tier: "experimental",
            evidence: null,
            reason: null,
            acknowledgeDestructive: !part.logic,
        };
    return partSupport(demoModel, part.name, "read");
}

// Demo tiers mirror the backend: exact parts from the same rules, and the
// T48 memory family default for the rest.
export const demoEntries: CatalogEntry[] = parts.map((part) => ({
    name: part.name,
    manufacturer: part.manufacturer,
    category: part.category,
    support: demoSupport(part),
}));

export const unavailable = {
    available: false,
    reason: "This chip and operation have not been validated on a T48.",
};

const enabled: ActionAvailability = { available: true, reason: "" };

function directPlacement(pins: number) {
    return {
        socketPins: 40,
        chipPinToSocket: Array.from({ length: pins }, (_, index) =>
            index < pins / 2 ? index + 1 : index + 1 + 40 - pins,
        ),
    };
}

/** The adapter guidance the backend gives these demo packages. */
function demoAdapter(
    catalog: string,
    pins: number,
    dipName: string | undefined,
    supported: boolean,
): AdapterGuide {
    const name = catalog.replace(/\d+$/, "");
    return {
        package: {
            catalog,
            family: "smallOutline",
            name,
            pins,
            widthMil: null,
            note: null,
        },
        adapterCode: 0,
        dipEquivalent: dipName
            ? {
                  name: dipName,
                  pins,
                  placement: supported ? directPlacement(pins) : null,
              }
            : null,
    };
}

export function demoChip({
    name,
    manufacturer,
    support,
}: CatalogEntry): ChipDetail {
    const part = parts.find((candidate) => candidate.name === name);
    const pins = part?.pins ?? 0;
    const supported = support.tier !== "unavailable";
    const blocked = (reason: string) => ({ available: false, reason });
    const logic = part?.logic === true;
    const read =
        supported && !logic
            ? enabled
            : blocked(
                  logic && supported
                      ? reasons.unvalidated
                      : (support.reason ?? unavailable.reason),
              );
    const write =
        !supported || logic
            ? read
            : part?.noWrite
              ? blocked(part.noWrite)
              : enabled;
    const adapterPackage = part?.adapterPackage ?? null;
    return {
        name,
        manufacturer,
        programmerModel: demoModel,
        support,
        codeMemoryBytes: part?.bytes ?? 0,
        fuseCount: null,
        standardFuseCount: null,
        omittedSignature: null,
        additionalRegions: [],
        pinCount: pins,
        adapterCode: 0,
        adapterPackage,
        adapter: adapterPackage
            ? demoAdapter(adapterPackage, pins, part?.dipEquivalent, supported)
            : null,
        expectedId: part?.expectedId ?? null,
        placement: supported && !adapterPackage ? directPlacement(pins) : null,
        capabilities: {
            read,
            readId:
                supported && !logic && part?.expectedId === undefined
                    ? blocked(reasons.noChipId)
                    : read,
            blankCheck: read,
            program: write,
            erase: write,
            verify: read,
            checkContacts: read,
            logicTest:
                logic && supported
                    ? enabled
                    : blocked(support.reason ?? reasons.unvalidated),
        },
        logic: logic
            ? { vectorCount: 4, supply: "5", supplyPins: [14], groundPins: [7] }
            : null,
    };
}
