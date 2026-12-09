import { useTranslation } from "../../shared/i18n";
import { Check, MagnifyingGlass, X } from "@phosphor-icons/react";
import { useEffect, useRef, useState } from "react";
import type {
    CatalogEntry,
    ChipCategory,
    ChipDetail,
} from "../../shared/contracts";
import WorkspaceDialog from "../../shared/WorkspaceDialog";
import { chipDetail, matchesSearch, searchCatalog } from "./catalogClient";
import { chipCategories, chipCategoryTag } from "./chipCategories";
import { ChipResultLabel } from "./chipNames";
import "./chips.css";

// Entries the app handles itself, listed ahead of the programmer catalog.
export type PinnedEntry = CatalogEntry & { badge: string };

type ChipPickerProps = {
    open: boolean;
    demo: boolean;
    // The backend resolves the catalog for the connected model; search again when it changes.
    programmerModel: string | null;
    selectedName?: string;
    pinned: PinnedEntry[];
    onClose: () => void;
    onSelect: (chip: ChipDetail) => void;
    onSelectPinned: (entry: PinnedEntry) => void;
    /** Opens auto-find, offered with the logic IC filter. */
    onAutoFind: () => void;
    /** Opens SPI autodetect, offered with the SPI filter. */
    onSpiDetect: () => void;
};

export default function ChipPicker(props: ChipPickerProps) {
    const t = useTranslation();
    const { demo, programmerModel, selectedName } = props;
    const [query, setQuery] = useState("");
    const searchTerm = query.trim().toLowerCase();
    const [catalogAttempt, setCatalogAttempt] = useState(0);
    const [category, setCategory] = useState<ChipCategory | null>(null);
    const [catalog, setCatalog] = useState<{
        query: string;
        category: ChipCategory | null;
        attempt: number;
        model: string | null;
        entries: CatalogEntry[];
        error?: string;
    } | null>(null);
    const catalogPending =
        catalog?.query !== searchTerm ||
        catalog?.category !== category ||
        catalog?.attempt !== catalogAttempt ||
        catalog?.model !== programmerModel;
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
            model: programmerModel,
        };
        const timer = window.setTimeout(
            async () => {
                try {
                    const entries = await searchCatalog(
                        demo,
                        searchTerm,
                        category,
                    );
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
    }, [searchTerm, category, catalogAttempt, demo, programmerModel]);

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
            const detail = await chipDetail(demo, entry);
            if (request !== selection.current) return;
            props.onSelect(detail);
            closePicker();
        } catch (reason) {
            if (request !== selection.current) return;
            setLoadingChip(false);
            setSelectionError(
                t("chips.couldNotLoad", {
                    name: entry.name,
                    error: t(String(reason)),
                }),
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
                    {t("chips.selectAChip")}
                </h2>
                <div className="chip-search-field">
                    <MagnifyingGlass size={16} aria-hidden="true" />
                    <input
                        ref={searchRef}
                        id="chip-search"
                        type="search"
                        aria-label={t("chips.searchByPartNumberOr")}
                        placeholder={t("chips.searchByPartNumberOr")}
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
                            aria-label={t("chips.clearSearch")}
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
                        aria-label={t("chips.closeChipPicker")}
                    >
                        <kbd>Esc</kbd>
                    </button>
                </div>
                {/* biome-ignore lint/a11y/useSemanticElements: a fieldset cannot lay out as a wrapping row here */}
                <div
                    className="chip-filters"
                    role="group"
                    aria-label={t("chips.chipType")}
                >
                    {[
                        { id: null, label: t("chips.all") },
                        ...chipCategories,
                    ].map(({ id, label }) => (
                        <button
                            type="button"
                            key={id ?? "all"}
                            className="chip-filter"
                            aria-pressed={category === id}
                            disabled={loadingChip}
                            onClick={() => changeCategory(id)}
                        >
                            {t(label)}
                        </button>
                    ))}
                </div>
                {category === "logic" && (
                    <button
                        type="button"
                        className="secondary chip-picker-auto-find"
                        disabled={loadingChip}
                        onClick={() => {
                            closePicker();
                            props.onAutoFind();
                        }}
                    >
                        <MagnifyingGlass size={13} aria-hidden="true" />
                        {t("logic.identifyUnmarked")}
                    </button>
                )}
                {category === "spi" && (
                    <button
                        type="button"
                        className="secondary chip-picker-auto-find"
                        disabled={loadingChip}
                        onClick={() => {
                            closePicker();
                            props.onSpiDetect();
                        }}
                    >
                        <MagnifyingGlass size={13} aria-hidden="true" />
                        {t("spiDetect.open")}
                    </button>
                )}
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
                                    ? t("chips.loadingCatalog")
                                    : catalog?.error
                                      ? t("chips.catalogUnavailable")
                                      : t("chips.noMatchingChips")}
                            </strong>
                            {!catalogPending &&
                                (catalog?.error ? (
                                    <>
                                        <p>{t(catalog.error)}</p>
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
                                            {t("operations.retry")}
                                        </button>
                                    </>
                                ) : (
                                    <p>
                                        {category
                                            ? t(
                                                  "Try another type or a shorter part number.",
                                              )
                                            : t("Try a shorter part number.")}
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
                        <ChipResultLabel
                            entry={entry}
                            note={
                                entry.support.reason
                                    ? t(entry.support.reason)
                                    : undefined
                            }
                        />
                        <span
                            className="chip-result-type"
                            data-pinned={"badge" in entry || undefined}
                        >
                            {"badge" in entry
                                ? t(entry.badge)
                                : t(chipCategoryTag(entry.category))}
                        </span>
                        <span className="chip-result-check">
                            {entry.name === selectedName && (
                                <Check
                                    size={15}
                                    weight="bold"
                                    aria-label={t("chips.selected")}
                                />
                            )}
                        </span>
                    </button>
                ))}
            </div>
            <footer className="chip-picker-footer">
                <span role="status">
                    {loadingChip
                        ? t("chips.loadingChipDetails")
                        : catalogPending
                          ? t("chips.searchingCatalog")
                          : !catalog?.error &&
                            t(
                                entries.length === 100
                                    ? "{{count}} matches shown"
                                    : "{{count}} matches",
                                { count: entries.length },
                            )}
                </span>
                <span className="chip-picker-keys">
                    <span>
                        <kbd>↑↓</kbd>
                        {t("chips.navigate")}
                    </span>
                    <span>
                        <kbd>↵</kbd>
                        {t("chips.select")}
                    </span>
                </span>
            </footer>
        </WorkspaceDialog>
    );
}
