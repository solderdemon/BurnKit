import { CaretDown, Check } from "@phosphor-icons/react";
import {
    type CSSProperties,
    type KeyboardEvent,
    useEffect,
    useId,
    useRef,
    useState,
} from "react";
import { useTypeahead } from "./useTypeahead";
import "./select.css";

export type SelectOption<T extends string> = {
    value: T;
    label: string;
    decoration?: string;
};

function optionLabel({ label, decoration }: SelectOption<string>) {
    return (
        <>
            {decoration && <span aria-hidden="true">{decoration} </span>}
            {label}
        </>
    );
}

const gap = 4;
const margin = 8;
const maxHeight = 320;

/** Places the list below the button, or above it when there is more room. */
function listPosition(button: HTMLElement, optionCount: number): CSSProperties {
    const box = button.getBoundingClientRect();
    const below = window.innerHeight - box.bottom - gap - margin;
    const above = box.top - gap - margin;
    const wanted = Math.min(maxHeight, optionCount * 28 + 10);
    const up = below < wanted && above > below;
    return {
        left: box.left,
        minWidth: box.width,
        maxWidth: window.innerWidth - box.left - margin,
        maxHeight: Math.min(maxHeight, up ? above : below),
        ...(up
            ? { bottom: window.innerHeight - box.top + gap }
            : { top: box.bottom + gap }),
    };
}

/** A dropdown drawn by the app, so it looks the same on every platform. */
export default function Select<T extends string>({
    value,
    options,
    onChange,
    id,
    disabled,
    "aria-label": ariaLabel,
}: {
    value: T;
    options: SelectOption<T>[];
    onChange: (value: T) => void;
    id?: string;
    disabled?: boolean;
    "aria-label"?: string;
}) {
    const listId = useId();
    const button = useRef<HTMLButtonElement>(null);
    const list = useRef<HTMLDivElement>(null);
    const [position, setPosition] = useState<CSSProperties | null>(null);
    const [active, setActive] = useState(0);
    const typeahead = useTypeahead();
    const selected = options.findIndex((option) => option.value === value);
    const open = position !== null && !disabled;

    function show() {
        if (!button.current) return;
        // WebKit on macOS does not focus a button on click.
        button.current.focus();
        setActive(Math.max(selected, 0));
        setPosition(listPosition(button.current, options.length));
    }

    function choose(index: number) {
        setPosition(null);
        const option = options[index];
        if (option && option.value !== value) onChange(option.value);
    }

    useEffect(() => {
        if (!open) return;
        const close = () => setPosition(null);
        function closeOutside(event: Event) {
            const target = event.target as Node;
            if (
                !list.current?.contains(target) &&
                !(
                    event.type === "pointerdown" &&
                    button.current?.contains(target)
                )
            )
                close();
        }
        document.addEventListener("pointerdown", closeOutside);
        document.addEventListener("scroll", closeOutside, true);
        window.addEventListener("resize", close);
        window.addEventListener("blur", close);
        return () => {
            document.removeEventListener("pointerdown", closeOutside);
            document.removeEventListener("scroll", closeOutside, true);
            window.removeEventListener("resize", close);
            window.removeEventListener("blur", close);
        };
    }, [open]);

    useEffect(() => {
        if (!open) return;
        // Scrolls only the list: scrollIntoView could scroll the page too.
        const box = list.current;
        const option = box?.children[active];
        if (!box || !(option instanceof HTMLElement)) return;
        const bottom = option.offsetTop + option.offsetHeight;
        if (option.offsetTop < box.scrollTop) box.scrollTop = option.offsetTop;
        else if (bottom > box.scrollTop + box.clientHeight)
            box.scrollTop = bottom - box.clientHeight;
    }, [open, active]);

    function handleKey(event: KeyboardEvent) {
        if (event.key === "Tab") {
            if (open) choose(active);
            return;
        }
        if (event.ctrlKey || event.metaKey) return;
        const last = options.length - 1;
        const match = typeahead(
            event.key,
            options.map((option) => option.label),
            open ? active : selected,
        );
        if (match !== null) {
            if (match >= 0) {
                if (open) setActive(match);
                else choose(match);
            }
        } else if (!open) {
            // Space and Enter open the list through the button's own click.
            if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
            show();
        } else if (event.key === "Enter" || event.key === " ") {
            choose(active);
        } else if (event.key === "Escape") {
            setPosition(null);
        } else if (event.key === "ArrowDown") {
            setActive(Math.min(active + 1, last));
        } else if (event.key === "ArrowUp") {
            setActive(Math.max(active - 1, 0));
        } else if (event.key === "Home" || event.key === "PageUp") {
            setActive(0);
        } else if (event.key === "End" || event.key === "PageDown") {
            setActive(last);
        } else return;
        // Keeps dialogs and app shortcuts from acting on the same key.
        event.preventDefault();
        event.stopPropagation();
    }

    return (
        <div className="select">
            <button
                ref={button}
                id={id}
                type="button"
                role="combobox"
                className="select-button"
                disabled={disabled}
                aria-label={ariaLabel}
                aria-haspopup="listbox"
                aria-expanded={open}
                aria-controls={open ? listId : undefined}
                aria-activedescendant={open ? `${listId}-${active}` : undefined}
                onMouseDown={(event) => {
                    // WebKit can blur the trigger before the click toggles it.
                    if (open && event.button === 0) event.preventDefault();
                }}
                onClick={() => (open ? setPosition(null) : show())}
                onBlur={() => setPosition(null)}
                onKeyDown={handleKey}
            >
                {/* Every label takes part in layout: the widest sets the width. */}
                <span className="select-value">
                    {options.map((option) => (
                        <span
                            key={option.value}
                            data-selected={option.value === value || undefined}
                        >
                            {optionLabel(option)}
                        </span>
                    ))}
                </span>
                <CaretDown size={12} aria-hidden="true" />
            </button>
            {open && (
                <div
                    ref={list}
                    id={listId}
                    role="listbox"
                    tabIndex={-1}
                    aria-label={ariaLabel}
                    aria-labelledby={ariaLabel ? undefined : id}
                    className="select-list"
                    style={position}
                    // Keeps the focus on the button.
                    onMouseDown={(event) => event.preventDefault()}
                >
                    {options.map((option, index) => (
                        <div
                            key={option.value}
                            id={`${listId}-${index}`}
                            role="option"
                            tabIndex={-1}
                            className="select-option"
                            aria-selected={index === selected}
                            data-active={index === active || undefined}
                            onPointerMove={() => setActive(index)}
                            onMouseUp={(event) => {
                                if (event.button === 0) choose(index);
                            }}
                        >
                            <Check size={13} weight="bold" aria-hidden="true" />
                            <span>{optionLabel(option)}</span>
                        </div>
                    ))}
                </div>
            )}
        </div>
    );
}
