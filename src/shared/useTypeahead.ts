import { useRef } from "react";

const resetDelay = 700;

/**
 * Finds the option whose label starts with the typed text. Returns null when
 * the key is not part of a search, and -1 when nothing matches.
 */
export function useTypeahead() {
    const typed = useRef({ text: "", time: 0 });

    return (key: string, labels: string[], current: number) => {
        const now = Date.now();
        const previous =
            now - typed.current.time < resetDelay ? typed.current.text : "";
        if ([...key].length !== 1 || (key === " " && !previous)) return null;
        const text = previous + key.toLocaleLowerCase();
        typed.current = { text, time: now };
        // A repeated letter steps through the options that start with it.
        const repeated = [...text].every((letter) => letter === text[0]);
        const prefix = repeated ? text[0] : text;
        const start = repeated ? current + 1 : Math.max(current, 0);
        for (let step = 0; step < labels.length; step += 1) {
            const index = (start + step) % labels.length;
            if (labels[index].toLocaleLowerCase().startsWith(prefix))
                return index;
        }
        return -1;
    };
}
