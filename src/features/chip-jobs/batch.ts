import { useState } from "react";
import type {
    SerialChecksum,
    SerialFormat,
    SerialPatch,
} from "../../shared/contracts";

/** The chips programmed in a row, and those that failed. */
export type ProgramCount = { passed: number; failed: number };

export const noProgramCount: ProgramCount = { passed: 0, failed: 0 };

export type SerialSettings = {
    enabled: boolean;
    /** The serial the next chip gets. */
    next: number;
    address: number;
    width: number;
    format: SerialFormat;
    littleEndian: boolean;
    checksum: SerialChecksum;
};

const storageKey = "burnkit.serialNumber";

const defaults: SerialSettings = {
    enabled: false,
    next: 1,
    address: 0,
    width: 4,
    format: "bin",
    littleEndian: true,
    checksum: "none",
};

export const binWidths = [1, 2, 4, 8];

/** The bytes the serial takes in the image, its checksum included. */
export function serialLength(settings: SerialSettings) {
    const digits =
        settings.format === "bin"
            ? settings.width
            : settings.format === "ascii"
              ? settings.width + 1
              : Math.ceil(settings.width / 2);
    return digits + (settings.checksum === "none" ? 0 : 1);
}

/** Why the serial cannot be written into an image of `size` bytes, if it cannot. */
export function serialProblem(settings: SerialSettings, size: number) {
    const { format, width, next } = settings;
    if (!Number.isSafeInteger(next) || next < 0)
        return "operations.serialValue";
    if (format === "bin") {
        if (!binWidths.includes(width)) return "operations.serialWidth";
        if (width < 7 && next >= 2 ** (8 * width))
            return "operations.serialTooLarge";
    } else {
        if (!Number.isInteger(width) || width < 1 || width > 15)
            return "operations.serialDigits";
        if (next >= 10 ** width) return "operations.serialTooLarge";
    }
    if (
        !Number.isSafeInteger(settings.address) ||
        settings.address < 0 ||
        settings.address + serialLength(settings) > size
    )
        return "operations.serialOutside";
    return null;
}

/** The serial as the dialog shows it. */
export function serialLabel({ next, format, width }: SerialSettings) {
    return format === "bin"
        ? `0x${next
              .toString(16)
              .toUpperCase()
              .padStart(width * 2, "0")}`
        : next.toString().padStart(width, "0");
}

function savedSettings(): SerialSettings {
    try {
        const saved = JSON.parse(localStorage.getItem(storageKey) ?? "{}");
        const settings = { ...defaults };
        for (const key of Object.keys(defaults) as (keyof SerialSettings)[])
            if (typeof saved?.[key] === typeof defaults[key])
                Object.assign(settings, { [key]: saved[key] });
        return settings;
    } catch {
        return { ...defaults };
    }
}

/** The serial number settings, kept between sessions. */
export function useSerialNumber() {
    const [settings, setSettings] = useState(savedSettings);

    function update(
        next:
            | Partial<SerialSettings>
            | ((current: SerialSettings) => Partial<SerialSettings>),
    ) {
        setSettings((current) => {
            const updated = {
                ...current,
                ...(typeof next === "function" ? next(current) : next),
            };
            try {
                localStorage.setItem(storageKey, JSON.stringify(updated));
            } catch {
                // The settings then last for this session.
            }
            return updated;
        });
    }

    return {
        settings,
        update,
        /** The patch for the next chip, or null when serials are off. */
        patch: (): SerialPatch | null =>
            settings.enabled
                ? {
                      value: settings.next,
                      address: settings.address,
                      width: settings.width,
                      format: settings.format,
                      littleEndian: settings.littleEndian,
                      checksum: settings.checksum,
                  }
                : null,
        /** Moves on to the next serial after a chip passed. */
        advance: () => update((current) => ({ next: current.next + 1 })),
    };
}
