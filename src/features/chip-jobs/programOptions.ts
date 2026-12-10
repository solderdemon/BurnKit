import { useEffect, useState } from "react";
import type {
    ChipDetail,
    MemoryRegion,
    ProgramOptions,
} from "../../shared/contracts";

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

/** The remembered steps of Program, which a project saves. */
export function savedOptions(): ProgramOptions {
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

/**
 * Whether the chip has the step: never (the option is hidden), always (shown
 * on and locked), or as a choice.
 */
type Support = "absent" | "always" | "choice";

function support(
    option: ProgramOption,
    chip: ChipDetail,
    region: MemoryRegion,
): Support {
    if (
        region === "data" &&
        (option === "erase" ||
            option === "blankCheck" ||
            option === "skipBlank")
    ) {
        // Erasing would clear the code memory too, and the blank check covers
        // only the code memory: the EEPROM is written over in place.
        return "absent";
    }
    if (chip.fuseCount !== null) {
        // A PLD is always erased, and its fuses are written row by row.
        if (option === "erase") return "always";
        return option === "verify" ? "choice" : "absent";
    }
    const { capabilities } = chip;
    const available = {
        checkContacts: capabilities.checkContacts.available,
        checkId: capabilities.readId.available,
        erase: capabilities.erase.available,
        blankCheck: capabilities.blankCheck.available,
        // Skipped blocks must be known to be blank.
        skipBlank:
            capabilities.erase.available || capabilities.blankCheck.available,
        verify: capabilities.verify.available,
    }[option];
    return available ? "choice" : "absent";
}

/** The value the step is fixed to on this chip, or null for a choice. */
function fixedValue(
    option: ProgramOption,
    chip: ChipDetail,
    region: MemoryRegion,
    chosen: ProgramOptions,
): boolean | null {
    switch (support(option, chip, region)) {
        case "absent":
            return false;
        case "always":
            return true;
    }
    if (option === "skipBlank") {
        const erases =
            fixedValue("erase", chip, region, chosen) ?? chosen.erase;
        const checks =
            fixedValue("blankCheck", chip, region, chosen) ?? chosen.blankCheck;
        return erases || checks ? null : false;
    }
    return null;
}

/** Remembers the steps of a project for the next Program. */
export function rememberOptions(options: ProgramOptions) {
    try {
        localStorage.setItem(preference, JSON.stringify(options));
    } catch {
        // Storage can be unavailable.
    }
}

/**
 * The remembered choice of steps, and what it comes to on this chip and
 * region.
 */
export function useProgramOptions(chip: ChipDetail, region: MemoryRegion) {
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
        options[name] = fixedValue(name, chip, region, chosen) ?? chosen[name];
    return {
        options,
        /** The steps the chip has, in the order they run. */
        shown: programOptions.filter(
            ({ name }) => support(name, chip, region) !== "absent",
        ),
        isFixed: (name: ProgramOption) =>
            fixedValue(name, chip, region, chosen) !== null,
        setOption: (name: ProgramOption, value: boolean) =>
            setChosen((current) => ({ ...current, [name]: value })),
    };
}
