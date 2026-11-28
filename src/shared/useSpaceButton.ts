import { useEffect, useRef } from "react";

/** Focuses a dialog's main button and lets Space press it from anywhere but another control. */
export function useSpaceButton() {
    const ref = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        const button = ref.current;
        button?.focus();

        function handleSpace(event: KeyboardEvent) {
            if (
                event.key !== " " ||
                event.defaultPrevented ||
                event.altKey ||
                event.ctrlKey ||
                event.metaKey ||
                event.shiftKey
            ) {
                return;
            }
            if (
                event.target instanceof Element &&
                event.target !== button &&
                event.target.closest("button, input")
            ) {
                return;
            }
            event.preventDefault();
            if (!event.repeat) button?.click();
        }

        window.addEventListener("keydown", handleSpace);
        return () => window.removeEventListener("keydown", handleSpace);
    }, []);

    return ref;
}
