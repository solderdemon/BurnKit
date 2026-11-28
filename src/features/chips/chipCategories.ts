import type { ChipCategory } from "../../shared/contracts";

// Picker order: memories first, then programmable devices, then testers.
export const chipCategories: {
    id: ChipCategory;
    label: string;
    tag: string;
}[] = [
    { id: "parallelRom", label: "EPROM / EEPROM", tag: "(E)EPROM" },
    { id: "serialEeprom", label: "Serial EEPROM", tag: "Serial" },
    { id: "spi", label: "SPI", tag: "SPI" },
    { id: "norFlash", label: "NOR flash", tag: "NOR" },
    { id: "nand", label: "NAND", tag: "NAND" },
    { id: "mcu", label: "MCU", tag: "MCU" },
    { id: "pld", label: "PLD", tag: "PLD" },
    { id: "sram", label: "SRAM", tag: "SRAM" },
    { id: "logic", label: "Logic", tag: "Logic" },
    { id: "other", label: "Other", tag: "Other" },
];

const tags = new Map(chipCategories.map(({ id, tag }) => [id, tag]));

export function chipCategoryTag(category: ChipCategory) {
    return tags.get(category) ?? "Other";
}
