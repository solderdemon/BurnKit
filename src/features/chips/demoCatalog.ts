import type { CatalogEntry, ChipDetail } from "../../shared/contracts";
import {
    defaultModel as demoModel,
    partSupport,
} from "../../shared/supportTiers";

const entries: Omit<CatalogEntry, "support">[] = [
    { name: "SST39SF040", manufacturer: "Microchip", category: "norFlash" },
    { name: "W25Q64FV@SOIC8", manufacturer: "Winbond", category: "spi" },
    {
        name: "AT28C256@DIP28",
        manufacturer: "Microchip",
        category: "parallelRom",
    },
    { name: "M27C256B@DIP28", manufacturer: "ST", category: "parallelRom" },
    {
        name: "AT24C256@SOIC8",
        manufacturer: "Microchip",
        category: "serialEeprom",
    },
    {
        name: "DS35M1GA(x1+ISP)@SOP16",
        manufacturer: "DOSILICON",
        category: "nand",
    },
    { name: "ATMEGA328P@DIP28", manufacturer: "Microchip", category: "mcu" },
    { name: "ATF22V10C@DIP24", manufacturer: "Microchip", category: "pld" },
    { name: "7400", manufacturer: "Logic Ic", category: "logic" },
];

// Demo tiers come from the same rules as the backend, by exact part.
export const demoEntries: CatalogEntry[] = entries.map((entry) => ({
    ...entry,
    support: partSupport(demoModel, entry.name, "read"),
}));
export const unavailable = {
    available: false,
    reason: "This chip and operation have not been validated on a T48.",
};
const unsupportedFamily = {
    available: false,
    reason: "This chip family is not yet supported.",
};
export function demoChip({
    name,
    manufacturer,
    support,
}: CatalogEntry): ChipDetail {
    const entry = { name, manufacturer };
    const supported = support.tier !== "unavailable";
    const read = supported
        ? { available: true, reason: "" }
        : unsupportedFamily;
    return {
        ...entry,
        programmerModel: demoModel,
        support,
        codeMemoryBytes: supported
            ? 524288
            : entry.name.startsWith("W25")
              ? 8388608
              : 32768,
        fuseCount: null,
        standardFuseCount: null,
        omittedSignature: null,
        additionalRegions: [],
        pinCount: supported ? 32 : entry.name.startsWith("W25") ? 8 : 28,
        adapterCode: 0,
        expectedId: supported ? 0xbfb7 : null,
        placement: supported
            ? {
                  socketPins: 40,
                  chipPinToSocket: Array.from(
                      { length: 32 },
                      (_, index) => index + (index < 16 ? 1 : 9),
                  ),
              }
            : null,
        capabilities: {
            read,
            readId: read,
            blankCheck: read,
            program: read,
            erase: read,
            verify: read,
            checkContacts: read,
        },
    };
}
