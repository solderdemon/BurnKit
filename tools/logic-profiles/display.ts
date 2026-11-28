import { type Expect, type Row, bit, numbers, profile } from "./profile";

// Lit segments of each digit; 6 and 9 have tails only on the 74246 family.
const digits = [
    "abcdef",
    "bc",
    "abdeg",
    "abcdg",
    "bcfg",
    "acdfg",
    "cdefg",
    "abc",
    "abcdefg",
    "abcfg",
];
const tailed = digits.with(6, "acdefg").with(9, "abcdfg");

function driver(
    names: string,
    pins: string,
    font: string[],
    segment: (lit: boolean) => Expect,
) {
    const lampAndRipple = pins.includes("LT");
    const code = (value: number): Row => ({
        A: bit(value, 0),
        B: bit(value, 1),
        C: bit(value, 2),
        D: bit(value, 3),
    });
    const controls: Row = lampAndRipple ? { LT: 1, RBI: 1, BI: 1 } : { BI: 1 };
    const rows: Row[] = numbers(10).map((value) => ({
        ...code(value),
        ...controls,
    }));
    rows.push({ ...code(8), ...controls, BI: 0 });
    if (lampAndRipple) {
        rows.push({ ...code(1), ...controls, LT: 0 });
        // A blanked zero pulls the shared BI/RBO pin low.
        rows.push({ ...code(0), LT: 1, RBI: 0 });
    }
    return profile(names, pins, rows, (row) => {
        const value = ["A", "B", "C", "D"].reduce(
            (sum, pin, i) => sum + (row[pin] === 1 ? 1 << i : 0),
            0,
        );
        const rippled = row.BI === undefined;
        const lit =
            rippled || row.BI === 0
                ? ""
                : row.LT === 0
                  ? "abcdefg"
                  : font[value];
        const outputs: Record<string, Expect> = rippled ? { BI: 0 } : {};
        for (const name of "abcdefg") outputs[name] = segment(lit.includes(name));
        return outputs;
    });
}

const pins16 = "B C LT BI RBI D A G e d c b a g f V";
const activeLow = (lit: boolean): Expect => (lit ? 0 : "Z");

export const displayProfiles = [
    // The vendored 7447 expects driven highs from open-collector outputs.
    driver("7446,7447", pins16, digits, activeLow),
    driver("74246", pins16, tailed, activeLow),
    driver("7448", pins16, digits, (lit) => (lit ? 1 : 0)),
    driver("7449", "B C BI D A e G d c b a g f V", digits, (lit) =>
        lit ? "Z" : 0,
    ),
];
