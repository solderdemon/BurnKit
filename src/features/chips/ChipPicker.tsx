import {
    CaretRight,
    Check,
    Cpu,
    MagnifyingGlass,
    X,
} from "@phosphor-icons/react";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import type { CatalogEntry, ChipDetail } from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { ChipResultLabel } from "./chipNames";
import { demoChip, demoEntries } from "./demoCatalog";

type ChipPickerProps = {
    open: boolean;
    onClose: () => void;
} & (
    | {
          chip: ChipDetail | null;
          demo: boolean;
          onSelect: (chip: ChipDetail) => void;
      }
    | {
          entries: CatalogEntry[];
          selectedName?: string;
          onSelectEntry: (entry: CatalogEntry) => void;
      }
);

function matchesSearch({ name, manufacturer }: CatalogEntry, query: string) {
    return query
        .split(/\s+/)
        .every(
            (term) =>
                name.toLowerCase().includes(term) ||
                manufacturer.toLowerCase().includes(term),
        );
}

export default function ChipPicker(props: ChipPickerProps) {
    const localEntries = "entries" in props ? props.entries : null;
    const selectedName =
        "entries" in props ? props.selectedName : props.chip?.name;
    const demo = "demo" in props && props.demo;
    const [query, setQuery] = useState("");
    const searchTerm = query.trim().toLowerCase();
    const [catalogAttempt, setCatalogAttempt] = useState(0);
    const [catalog, setCatalog] = useState<{
        query: string;
        attempt: number;
        entries: CatalogEntry[];
        error?: string;
    } | null>(null);
    const catalogPending =
        !localEntries &&
        (catalog?.query !== searchTerm || catalog?.attempt !== catalogAttempt);
    const entries =
        localEntries?.filter((entry) => matchesSearch(entry, searchTerm)) ??
        catalog?.entries ??
        [];
    const resultsRef = useRef<HTMLDivElement>(null);
    const searchRef = useRef<HTMLInputElement>(null);
    const [selectionError, setSelectionError] = useState("");
    const selection = useRef(0);
    const [loadingChip, setLoadingChip] = useState(false);
    useEffect(() => {
        if (localEntries) return;
        let active = true;
        const request = { query: searchTerm, attempt: catalogAttempt };
        const timer = window.setTimeout(
            async () => {
                try {
                    const entries = demo
                        ? demoEntries.filter((entry) =>
                              matchesSearch(entry, searchTerm),
                          )
                        : await invoke<CatalogEntry[]>("search_catalog", {
                              query: searchTerm,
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
    }, [searchTerm, catalogAttempt, demo, localEntries]);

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

    async function selectChip(entry: CatalogEntry) {
        if ("entries" in props) {
            props.onSelectEntry(entry);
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
            className={
                localEntries
                    ? "dialog chip-picker chip-picker-compact"
                    : "dialog chip-picker"
            }
        >
            <div className="chip-picker-header">
                <div className="chip-picker-heading">
                    <span className="chip-picker-symbol">
                        <Cpu size={22} aria-hidden="true" />
                    </span>
                    <h2 id="picker-title">
                        {localEntries ? "Select SRAM" : "Select a chip"}
                    </h2>
                    <button
                        type="button"
                        className="chip-picker-icon-button"
                        onClick={closePicker}
                        aria-label="Close chip picker"
                    >
                        <X size={18} aria-hidden="true" />
                    </button>
                </div>
                <div className="chip-search-field">
                    <MagnifyingGlass size={19} aria-hidden="true" />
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
                            if (
                                event.key === "ArrowDown" &&
                                !catalogPending &&
                                !loadingChip
                            ) {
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
                            className="chip-picker-icon-button"
                            aria-label="Clear search"
                            onClick={() => {
                                changeChipQuery("");
                                searchRef.current?.focus();
                            }}
                        >
                            <X size={15} aria-hidden="true" />
                        </button>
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
                                        Try a shorter part number or a
                                        manufacturer name.
                                    </p>
                                ))}
                        </div>
                    </div>
                )}
                {entries.map((entry) => (
                    <button
                        type="button"
                        className="chip-result"
                        key={entry.name}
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
                        {entry.name === selectedName ? (
                            <Check size={16} weight="bold" aria-hidden="true" />
                        ) : (
                            <CaretRight size={15} aria-hidden="true" />
                        )}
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
                <span>
                    <kbd>Esc</kbd> to close
                </span>
            </footer>
        </WorkspaceDialog>
    );
}
