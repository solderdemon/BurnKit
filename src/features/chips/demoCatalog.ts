import type { CatalogEntry, ChipDetail } from "../../shared/contracts";

export const demoEntries: CatalogEntry[] = [
    { name: "SST39SF040", manufacturer: "Microchip" },
    { name: "W25Q64FV (DIP8)", manufacturer: "Winbond" },
    { name: "AT28C256 (DIP28)", manufacturer: "Microchip" },
];
export const unavailable = {
    available: false,
    reason: "This chip and operation have not been validated on a T48.",
};
export function demoChip(entry: CatalogEntry): ChipDetail {
    const supported = entry.name === "SST39SF040";
    const read = supported ? { available: true, reason: "" } : unavailable;
    return {
        ...entry,
        codeMemoryBytes: supported
            ? 524288
            : entry.name.startsWith("W25")
              ? 8388608
              : 32768,
        fuseCount: null,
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
        },
    };
}
