import { useEffect, useState } from "react";
import type { ChipDetail, ProgramOptions } from "../../shared/contracts";

export type ProgramOption = keyof ProgramOptions;

/** In the order the steps run. */
export const programOptions: { name: ProgramOption; label: string }[] = [
    { name: "checkContacts", label: "operations.optionCheckContacts" },
    { name: "checkId", label: "operations.optionCheckId" },
    { name: "erase", label: "operations.optionErase" },
    { name: "blankCheck", label: "operations.optionBlankCheck" },
    { name: "skipBlank", label: "operations.optionSkipBlank" },
    { name: "verify", label: "operations.optionVerify" },
];

const preference = "burnkit.programOptions";
const defaults: ProgramOptions = {
    checkContacts: true,
    checkId: true,
    erase: true,
    blankCheck: true,
    skipBlank: true,
    verify: true,
};

function savedOptions(): ProgramOptions {
    const options = { ...defaults };
    try {
        const saved = JSON.parse(localStorage.getItem(preference) ?? "{}");
        for (const { name } of programOptions)
            if (typeof saved?.[name] === "boolean") options[name] = saved[name];
    } catch {
        // Unreadable preferences leave every step on.
    }
    return options;
}

/** The steps the chip has: the value it is fixed to, or null for a choice. */
function fixedValue(
    option: ProgramOption,
    chip: ChipDetail,
    chosen: ProgramOptions,
): boolean | null {
    if (chip.fuseCount !== null) {
        // A PLD is always erased, and its fuses are written row by row.
        if (option === "verify") return null;
        return option === "erase";
    }
    switch (option) {
        case "checkContacts":
            return chip.capabilities.checkContacts.available ? null : false;
        case "checkId":
            return chip.capabilities.readId.available ? null : false;
        case "skipBlank":
            // Skipped blocks must be known to be blank.
            return chosen.erase || chosen.blankCheck ? null : false;
        default:
            return null;
    }
}

/** The remembered choice of steps, and what it comes to on this chip. */
export function useProgramOptions(chip: ChipDetail) {
    const [chosen, setChosen] = useState(savedOptions);
    useEffect(() => {
        try {
            localStorage.setItem(preference, JSON.stringify(chosen));
        } catch {
            // The choice then lasts until the dialog closes.
        }
    }, [chosen]);

    const options = { ...chosen };
    for (const { name } of programOptions)
        options[name] = fixedValue(name, chip, chosen) ?? chosen[name];
    return {
        options,
        isFixed: (name: ProgramOption) =>
            fixedValue(name, chip, chosen) !== null,
        setOption: (name: ProgramOption, value: boolean) =>
            setChosen((current) => ({ ...current, [name]: value })),
    };
}
