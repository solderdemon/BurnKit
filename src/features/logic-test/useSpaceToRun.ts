import { useEffect } from "react";

// Open overlays and controls that use Space themselves.
const overlays =
    'dialog[open], [role="menu"], [popover]:popover-open:not([role="tooltip"])';
const controls =
    'button, input, select, textarea, summary, a[href], [contenteditable="true"], [role="button"], [role="separator"]';

/**
 * Runs the test on Space. A focused control keeps Space, except those marked
 * `data-yields-space`: they hold the focus after a chip is picked, and Enter
 * still activates them.
 */
export function useSpaceToRun(blocked: boolean, onRun: () => void) {
    useEffect(() => {
        function run(event: KeyboardEvent) {
            if (event.code !== "Space" || event.defaultPrevented) return;
            if (event.metaKey || event.ctrlKey || event.altKey) return;
            if (event.shiftKey || document.querySelector(overlays)) return;
            const control =
                event.target instanceof Element
                    ? event.target.closest(controls)
                    : null;
            if (control && !control.hasAttribute("data-yields-space")) return;
            event.preventDefault();
            if (!event.repeat && !blocked) onRun();
        }
        window.addEventListener("keydown", run);
        return () => window.removeEventListener("keydown", run);
    }, [blocked, onRun]);
}
