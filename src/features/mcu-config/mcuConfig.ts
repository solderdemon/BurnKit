import type {
    ConfigField,
    ConfigReport,
    ConfigRisk,
    ConfigSection,
    ConfigValue,
    JobRequest,
} from "../../shared/contracts";

type Translate = (
    key: string,
    values?: Record<string, string | number>,
) => string;

export const sectionLabels: Record<ConfigSection, string> = {
    fuse: "config.fuse",
    userId: "config.userId",
    lock: "config.lock",
};

export const riskLabels: Record<ConfigRisk, string> = {
    lockBits: "config.riskLockBits",
    programmingAccess: "config.riskProgrammingAccess",
    clockSource: "config.riskClockSource",
};

export function formatWord(value: number, digits: number) {
    return value.toString(16).toUpperCase().padStart(digits, "0");
}

/** A hex word as typed, with or without 0x; null when invalid or too wide. */
export function parseWord(text: string, field: ConfigField) {
    const digits = text.trim().replace(/^0x/i, "");
    if (!/^[0-9a-f]+$/i.test(digits)) return null;
    const value = Number.parseInt(digits, 16);
    return value < 16 ** field.digits ? value : null;
}

export function wordValue(values: ConfigValue[], name: string) {
    return values.find((value) => value.name === name)?.value ?? null;
}

/** Whether two values of a word agree in the bits the chip uses. */
export function sameWord(field: ConfigField, a: number, b: number) {
    return ((a ^ b) & field.mask) === 0;
}

const riskRank: Record<ConfigRisk, number> = {
    clockSource: 1,
    programmingAccess: 2,
    lockBits: 3,
};

function worseRisk(a: ConfigRisk | null, b: ConfigRisk | null) {
    return b !== null && (a === null || riskRank[b] > riskRank[a]) ? b : a;
}

/**
 * The risk of changing a word, as the backend judges it: that of the bits
 * that change where the word's bits are named, programming access for a
 * bit they do not name, and else the risk of the whole word.
 */
export function changeRisk(field: ConfigField, from: number, to: number) {
    if (field.bits.length === 0) return field.risk;
    const changed = (from ^ to) & field.mask;
    const named = field.bits.reduce((mask, bit) => mask | bit.mask, 0);
    let risk: ConfigRisk | null =
        (changed & ~named) !== 0 ? "programmingAccess" : null;
    for (const bit of field.bits) {
        if ((bit.mask & changed) !== 0) risk = worseRisk(risk, bit.risk);
    }
    return risk;
}

/** The named bits that differ between two values; an unnamed one by index. */
export function changedBits(field: ConfigField, from: number, to: number) {
    if (field.bits.length === 0) return [];
    const changed = (from ^ to) & field.mask;
    const named = field.bits.filter((bit) => (bit.mask & changed) !== 0);
    const covered = field.bits.reduce((mask, bit) => mask | bit.mask, 0);
    const unnamed = [...Array(field.digits * 4).keys()]
        .filter((index) => (changed & ~covered & (1 << index)) !== 0)
        .map((index) => `bit ${index}`);
    return [...named.map((bit) => bit.name), ...unnamed];
}

/** The bits of `value` under `mask`, highest first, as binary digits. */
export function bitDigits(value: number, mask: number) {
    let digits = "";
    for (let index = 15; index >= 0; index--) {
        if ((mask >> index) & 1) digits += (value >> index) & 1;
    }
    return digits;
}

export interface WordChange {
    field: ConfigField;
    from: number;
    to: number;
    risk: ConfigRisk | null;
}

/** The words whose proposed value differs from the chip in used bits. */
export function changedWords(
    fields: ConfigField[],
    observed: ConfigValue[],
    proposed: Record<string, number | null>,
): WordChange[] {
    return fields.flatMap((field) => {
        const from = wordValue(observed, field.name);
        const to = proposed[field.name];
        return from === null ||
            to === null ||
            to === undefined ||
            sameWord(field, from, to)
            ? []
            : [{ field, from, to, risk: changeRisk(field, from, to) }];
    });
}

/** The activity line of a finished Read Config or Write Config. */
export function configSummary(
    report: ConfigReport,
    writing: boolean,
    t: Translate,
) {
    if (!writing)
        return t("config.readComplete", { count: report.values.length });
    if (report.unset.length > 0)
        return t("config.unsetSummary", {
            words: report.unset.map(({ name }) => name).join(", "),
        });
    return t("config.writtenSummary", { words: report.written.join(", ") });
}

/** The demo ATmega328P: factory fuses, unlocked. */
let demoValues: ConfigValue[] = [
    { name: "lfuse", value: 0x62 },
    { name: "hfuse", value: 0xd9 },
    { name: "efuse", value: 0xff },
    { name: "lock", value: 0xff },
];

/** The demo chip's answer: its words, and after a write the words that took. */
export function simulateConfig(
    request: JobRequest,
    unsetScenario: boolean,
): ConfigReport {
    const write = request.config;
    if (!write) return { values: demoValues, written: [], unset: [] };
    const written = write.proposed.map(({ name }) => name);
    const unset = unsetScenario
        ? write.proposed.slice(0, 1).map(({ name, value }) => ({
              name,
              expected: value,
              actual: wordValue(demoValues, name) ?? 0,
          }))
        : [];
    demoValues = demoValues.map((current) => {
        const proposed = wordValue(write.proposed, current.name);
        return proposed === null ||
            unset.some(({ name }) => name === current.name)
            ? current
            : { ...current, value: proposed };
    });
    return { values: demoValues, written, unset };
}
