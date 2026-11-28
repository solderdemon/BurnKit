import { useEffect, useLayoutEffect, useRef, useState } from "react";
import "./tooltip.css";

const id = "app-tooltip";
const showDelay = 500;
/** Moving straight to another control shows its tooltip without the delay. */
const warmTime = 300;
const gap = 6;
const margin = 6;
/** On anchors wider than this the tooltip follows the pointer. */
const wideAnchor = 240;

type Shown = { anchor: HTMLElement; text: string; x: number };

function anchorOf(target: EventTarget | null) {
    return target instanceof Element
        ? target.closest<HTMLElement>("[data-tooltip]")
        : null;
}

/**
 * The one tooltip of the app: shows the `data-tooltip` text of the hovered
 * or Tab-focused element. An element that can be disabled gets the attribute
 * on a wrapper, because webviews drop pointer events of disabled controls.
 */
export default function Tooltip() {
    const ref = useRef<HTMLDivElement>(null);
    const [shown, setShown] = useState<Shown | null>(null);

    useEffect(() => {
        let hovered: HTMLElement | null = null;
        let described: Element | null = null;
        let timer = 0;
        let visible = false;
        let hiddenAt = 0;
        let pointerX = 0;
        let tabbed = false;

        function hide() {
            window.clearTimeout(timer);
            described?.removeAttribute("aria-describedby");
            described = null;
            if (visible) hiddenAt = Date.now();
            visible = false;
            setShown(null);
        }
        function show(anchor: HTMLElement, x: number | null) {
            const text = anchor.dataset.tooltip;
            if (!text || !anchor.isConnected) return;
            const box = anchor.getBoundingClientRect();
            visible = true;
            setShown({
                anchor,
                text,
                x:
                    x !== null && box.width > wideAnchor
                        ? x
                        : box.left + box.width / 2,
            });
        }
        function over(event: PointerEvent) {
            pointerX = event.clientX;
            const anchor = anchorOf(event.target);
            if (event.pointerType === "touch" || anchor === hovered) return;
            hovered = anchor;
            hide();
            if (!anchor) return;
            const delay = Date.now() - hiddenAt < warmTime ? 0 : showDelay;
            timer = window.setTimeout(() => show(anchor, pointerX), delay);
        }
        function move(event: PointerEvent) {
            pointerX = event.clientX;
        }
        function leave(event: PointerEvent) {
            if (event.relatedTarget) return;
            hovered = null;
            hide();
        }
        function keydown(event: KeyboardEvent) {
            tabbed = event.key === "Tab";
            hide();
        }
        function pointerdown() {
            tabbed = false;
            hide();
        }
        function focusin(event: FocusEvent) {
            // Focus moved by code, as when a dialog closes, shows nothing.
            const anchor = anchorOf(event.target);
            if (!tabbed || !anchor) return;
            hide();
            show(anchor, null);
            const target = event.target as Element;
            const text = anchor.dataset.tooltip;
            if (
                visible &&
                !target.hasAttribute("aria-describedby") &&
                target.getAttribute("aria-label") !== text &&
                target.textContent !== text
            ) {
                target.setAttribute("aria-describedby", id);
                described = target;
            }
        }

        const events = new AbortController();
        const options = { capture: true, signal: events.signal };
        document.addEventListener("pointerover", over, options);
        document.addEventListener("pointermove", move, options);
        document.addEventListener("pointerout", leave, options);
        document.addEventListener("pointerdown", pointerdown, options);
        document.addEventListener("keydown", keydown, options);
        document.addEventListener("focusin", focusin, options);
        document.addEventListener("focusout", hide, options);
        document.addEventListener("scroll", hide, options);
        window.addEventListener("resize", hide, options);
        window.addEventListener("blur", hide, { signal: events.signal });
        return () => {
            events.abort();
            hide();
        };
    }, []);

    // Follows the text of the shown control, and hides when it goes away.
    const anchor = shown?.anchor;
    useEffect(() => {
        if (!anchor) return;
        const observer = new MutationObserver(() => {
            const text = anchor.isConnected ? anchor.dataset.tooltip : "";
            setShown((last) =>
                !last || last.text === text
                    ? last
                    : text
                      ? { ...last, text }
                      : null,
            );
        });
        observer.observe(document.body, {
            childList: true,
            subtree: true,
            attributes: true,
            attributeFilter: ["data-tooltip"],
        });
        return () => observer.disconnect();
    }, [anchor]);

    useLayoutEffect(() => {
        const tip = ref.current;
        if (!tip || !shown) return;
        // A popover sits in the top layer, above modal dialogs.
        tip.showPopover();
        const box = shown.anchor.getBoundingClientRect();
        const { offsetWidth: width, offsetHeight: height } = tip;
        const right = window.innerWidth - width - margin;
        const left = Math.max(margin, Math.min(shown.x - width / 2, right));
        const below = box.bottom + gap;
        const fits = below + height + margin <= window.innerHeight;
        tip.style.left = `${left}px`;
        tip.style.top = `${fits ? below : Math.max(margin, box.top - gap - height)}px`;
        return () => tip.hidePopover();
    }, [shown]);

    return (
        <div ref={ref} id={id} role="tooltip" popover="manual">
            {shown?.text}
        </div>
    );
}
