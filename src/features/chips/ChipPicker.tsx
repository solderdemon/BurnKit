import { Check, MagnifyingGlass, X } from "@phosphor-icons/react";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type {
    CatalogEntry,
    ChipCategory,
    ChipDetail,
} from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { chipCategories, chipCategoryTag } from "./chipCategories";
import { ChipResultLabel } from "./chipNames";
import { demoChip, demoEntries } from "./demoCatalog";
import "./chips.css";

// Entries the app handles itself, listed ahead of the programmer catalog.
export type PinnedEntry = CatalogEntry & { badge: string };

type ChipPickerProps = {
    open: boolean;
    demo: boolean;
    selectedName?: string;
    pinned: PinnedEntry[];
    onClose: () => void;
    onSelect: (chip: ChipDetail) => void;
    onSelectPinned: (entry: PinnedEntry) => void;
};

function matchesSearch(
    { name, manufacturer, category }: CatalogEntry,
    query: string,
    filter: ChipCategory | null,
) {
    return (
        (!filter || category === filter) &&
        query
            .split(/\s+/)
            .every(
                (term) =>
                    name.toLowerCase().includes(term) ||
                    manufacturer.toLowerCase().includes(term),
            )
    );
}

export default function ChipPicker(props: ChipPickerProps) {
    const { demo, selectedName } = props;
    const [query, setQuery] = useState("");
    const searchTerm = query.trim().toLowerCase();
    const [catalogAttempt, setCatalogAttempt] = useState(0);
    const [category, setCategory] = useState<ChipCategory | null>(null);
    const [catalog, setCatalog] = useState<{
        query: string;
        category: ChipCategory | null;
        attempt: number;
        entries: CatalogEntry[];
        error?: string;
    } | null>(null);
    const catalogPending =
        catalog?.query !== searchTerm ||
        catalog?.category !== category ||
        catalog?.attempt !== catalogAttempt;
    const entries: (CatalogEntry | PinnedEntry)[] = [
        ...props.pinned.filter((entry) =>
            matchesSearch(entry, searchTerm, category),
        ),
        ...(catalog?.entries ?? []),
    ];
    const resultsRef = useRef<HTMLDivElement>(null);
    const searchRef = useRef<HTMLInputElement>(null);
    const [selectionError, setSelectionError] = useState("");
    const selection = useRef(0);
    const [loadingChip, setLoadingChip] = useState(false);
    useEffect(() => {
        let active = true;
        const request = {
            query: searchTerm,
            category,
            attempt: catalogAttempt,
        };
        const timer = window.setTimeout(
            async () => {
                try {
                    const entries = demo
                        ? demoEntries.filter((entry) =>
                              matchesSearch(entry, searchTerm, category),
                          )
                        : await invoke<CatalogEntry[]>("search_catalog", {
                              query: searchTerm,
                              category,
                          });
                    if (active) {
                        setCatalog({ ...request, entries });
                    }
                } catch (reason) {
                    if (active) {
                        setCatalog({
                            ...request,
                            entries: [],
                            error: String(reason),
                        });
                    }
                }
            },
            searchTerm ? 120 : 0,
        );
        return () => {
            active = false;
            window.clearTimeout(timer);
        };
    }, [searchTerm, category, catalogAttempt, demo]);

    function closePicker() {
        selection.current += 1;
        setLoadingChip(false);
        setSelectionError("");
        props.onClose();
    }

    function changeChipQuery(value: string) {
        setQuery(value);
        setSelectionError("");
        if (resultsRef.current) resultsRef.current.scrollTop = 0;
    }

    function changeCategory(next: ChipCategory | null) {
        setCategory(next);
        setSelectionError("");
        if (resultsRef.current) resultsRef.current.scrollTop = 0;
    }

    async function selectChip(entry: CatalogEntry | PinnedEntry) {
        if ("badge" in entry) {
            props.onSelectPinned(entry);
            closePicker();
            return;
        }
        const request = ++selection.current;
        setSelectionError("");
        setLoadingChip(true);
        try {
            const detail = demo
                ? demoChip(entry)
                : await invoke<ChipDetail>("chip_detail", { name: entry.name });
            if (request !== selection.current) return;
            props.onSelect(detail);
            closePicker();
        } catch (reason) {
            if (request !== selection.current) return;
            setLoadingChip(false);
            setSelectionError(
                `Could not load ${entry.name}. ${String(reason)}`,
            );
            if (resultsRef.current) resultsRef.current.scrollTop = 0;
        }
    }
    if (!props.open) return null;

    return (
        <WorkspaceDialog
            titleId="picker-title"
            onClose={closePicker}
            className="dialog chip-picker"
        >
            <div className="chip-picker-header">
                <h2 id="picker-title" className="chip-picker-title">
                    Select a chip
                </h2>
                <div className="chip-search-field">
                    <MagnifyingGlass size={16} aria-hidden="true" />
                    <input
                        ref={searchRef}
                        id="chip-search"
                        type="search"
                        aria-label="Search by part number or manufacturer"
                        placeholder="Search by part number or manufacturer"
                        value={query}
                        readOnly={loadingChip}
                        onChange={(event) =>
                            changeChipQuery(event.target.value)
                        }
                        onKeyDown={(event) => {
                            if (catalogPending || loadingChip) return;
                            if (event.key === "Enter" && entries[0]) {
                                event.preventDefault();
                                void selectChip(entries[0]);
                            } else if (event.key === "ArrowDown") {
                                const first =
                                    resultsRef.current?.querySelector<HTMLButtonElement>(
                                        ".chip-result",
                                    );
                                if (!first) return;
                                event.preventDefault();
                                first.focus();
                            }
                        }}
                    />
                    {query && !loadingChip && (
                        <button
                            type="button"
                            className="icon-button"
                            aria-label="Clear search"
                            onClick={() => {
                                changeChipQuery("");
                                searchRef.current?.focus();
                            }}
                        >
                            <X size={15} aria-hidden="true" />
                        </button>
                    )}
                    <button
                        type="button"
                        className="chip-picker-close"
                        onClick={closePicker}
                        aria-label="Close chip picker"
                    >
                        <kbd>Esc</kbd>
                    </button>
                </div>
                {/* biome-ignore lint/a11y/useSemanticElements: a fieldset cannot lay out as a wrapping row here */}
                <div
                    className="chip-filters"
                    role="group"
                    aria-label="Chip type"
                >
                    {[{ id: null, label: "All" }, ...chipCategories].map(
                        ({ id, label }) => (
                            <button
                                type="button"
                                key={id ?? "all"}
                                className="chip-filter"
                                aria-pressed={category === id}
                                disabled={loadingChip}
                                onClick={() => changeCategory(id)}
                            >
                                {label}
                            </button>
                        ),
                    )}
                </div>
            </div>
            <div
                className="chip-results"
                ref={resultsRef}
                aria-busy={catalogPending}
            >
                {selectionError && (
                    <p className="chip-picker-error" role="alert">
                        {selectionError}
                    </p>
                )}
                {!entries.length && (
                    <div className="chip-picker-state">
                        <div>
                            <strong>
                                {catalogPending
                                    ? "Loading catalog…"
                                    : catalog?.error
                                      ? "Catalog unavailable"
                                      : "No matching chips"}
                            </strong>
                            {!catalogPending &&
                                (catalog?.error ? (
                                    <>
                                        <p>{catalog.error}</p>
                                        <button
                                            type="button"
                                            className="secondary"
                                            onClick={() => {
                                                searchRef.current?.focus();
                                                setCatalogAttempt(
                                                    (attempt) => attempt + 1,
                                                );
                                            }}
                                        >
                                            Retry
                                        </button>
                                    </>
                                ) : (
                                    <p>
                                        {category
                                            ? "Try another chip type or a shorter part number."
                                            : "Try a shorter part number or a manufacturer name."}
                                    </p>
                                ))}
                        </div>
                    </div>
                )}
                {entries.map((entry, index) => (
                    <button
                        type="button"
                        className="chip-result"
                        key={
                            "badge" in entry
                                ? `pinned:${entry.name}`
                                : entry.name
                        }
                        data-default={
                            (index === 0 && searchTerm !== "") || undefined
                        }
                        aria-current={entry.name === selectedName || undefined}
                        aria-disabled={catalogPending || loadingChip}
                        tabIndex={catalogPending ? -1 : undefined}
                        onClick={() => {
                            if (!catalogPending && !loadingChip)
                                void selectChip(entry);
                        }}
                        onKeyDown={(event) => {
                            if (catalogPending || loadingChip) return;
                            if (event.key === "ArrowDown") {
                                event.preventDefault();
                                const next =
                                    event.currentTarget.nextElementSibling;
                                if (next instanceof HTMLButtonElement)
                                    next.focus();
                            } else if (event.key === "ArrowUp") {
                                event.preventDefault();
                                const previous =
                                    event.currentTarget.previousElementSibling;
                                if (previous instanceof HTMLButtonElement)
                                    previous.focus();
                                else searchRef.current?.focus();
                            }
                        }}
                    >
                        <ChipResultLabel entry={entry} />
                        <span
                            className="chip-result-type"
                            data-pinned={"badge" in entry || undefined}
                        >
                            {"badge" in entry
                                ? entry.badge
                                : chipCategoryTag(entry.category)}
                        </span>
                        <span className="chip-result-check">
                            {entry.name === selectedName && (
                                <Check
                                    size={15}
                                    weight="bold"
                                    aria-label="Selected"
                                />
                            )}
                        </span>
                    </button>
                ))}
            </div>
            <footer className="chip-picker-footer">
                <span role="status">
                    {loadingChip
                        ? "Loading chip details…"
                        : catalogPending
                          ? "Searching catalog…"
                          : !catalog?.error &&
                            `${entries.length} ${entries.length === 1 ? "match" : "matches"}${entries.length === 100 ? " shown" : ""}`}
                </span>
                <span className="chip-picker-keys">
                    <span>
                        <kbd>↑↓</kbd>Navigate
                    </span>
                    <span>
                        <kbd>↵</kbd>Select
                    </span>
                </span>
            </footer>
        </WorkspaceDialog>
    );
}
