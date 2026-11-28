export type Level = 0 | 1;
/** What a vector drives on an input: a level, or a low-high-low pulse. */
export type Drive = Level | "C";
/** What a vector expects on an output. `X` is not checked. */
export type Expect = Level | "Z" | "X";
export type Row = Record<string, Drive>;
export type Outputs = Record<string, Expect>;

export interface Profile {
    names: string[];
    pins: string[];
    vectors: string[][];
}

const bits = { 0: "0", 1: "1", C: "C" } as const;
const levels = { 0: "L", 1: "H", Z: "Z", X: "X" } as const;

/**
 * Runs the stimulus through the part's model. `pins` lists the package in
 * pin order: `G`, `V`, `-` for an unconnected pin, or a signal. A signal the
 * row drives is an input in that vector; the model answers for the rest.
 */
export function profile(
    names: string,
    pins: string,
    rows: Row[],
    model: (row: Row) => Outputs,
): Profile {
    const order = pins.split(/\s+/);
    const fail = (message: string): never => {
        throw new Error(`${names}: ${message}`);
    };
    // Only corner supply pins, so that a profile never adds a power layout.
    if (order.indexOf("G") !== order.length / 2 - 1) fail("ground pin");
    if (order.indexOf("V") !== order.length - 1) fail("supply pin");
    const vectors = rows.map((row) => {
        const outputs = model(row);
        for (const name of [...Object.keys(row), ...Object.keys(outputs)])
            if (!order.includes(name)) fail(`no pin ${name}`);
        return order.map((pin) => {
            if (pin === "G" || pin === "V") return pin;
            if (pin === "-") return "X";
            if (pin in row) return bits[row[pin]];
            if (!(pin in outputs)) fail(`pin ${pin} has no state`);
            return levels[outputs[pin]];
        });
    });
    // Every pin that is only an output must be seen both low and not low.
    for (const [index, pin] of order.entries()) {
        const seen = new Set(vectors.map((vector) => vector[index]));
        if (["0", "1", "C"].some((state) => seen.has(state))) continue;
        if (seen.has("L") !== (seen.has("H") || seen.has("Z")))
            fail(`output ${pin} never changes`);
    }
    return { names: names.split(","), pins: order, vectors };
}

export const numbers = (count: number) => [...Array(count).keys()];
export const bit = (value: number, index: number) =>
    ((value >> index) & 1) as Level;
export const not = (level: Level) => (level ? 0 : 1) as Level;
/** An open-collector output: it pulls low or floats. */
export const openCollector = (level: Level): Expect => (level ? "Z" : 0);

/** Signals `prefix0`, `prefix1`, … (or from `first`) for a value's bits. */
export function bus<T>(
    prefix: string,
    width: number,
    value: (index: number) => T,
    first = 0,
): Record<string, T> {
    return Object.fromEntries(
        numbers(width).map((i) => [`${prefix}${i + first}`, value(i)]),
    );
}
export const word = (prefix: string, width: number, value: number) =>
    bus(prefix, width, (i) => bit(value, i));
