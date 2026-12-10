import { Check, ClockCounterClockwise, Star } from "@phosphor-icons/react";
import { useTranslation } from "../../shared/i18n";
import type { CatalogEntry } from "../../shared/contracts";
import type { PinnedEntry } from "./ChipPicker";
import { chipCategoryTag } from "./chipCategories";
import { ChipResultLabel } from "./chipNames";

type ChipResultRowProps = {
    entry: CatalogEntry | PinnedEntry;
    isDefault: boolean;
    selected: boolean;
    disabled: boolean;
    pending: boolean;
    favorite: boolean;
    /** Listed among the recent chips. */
    recent: boolean;
    onSelect: () => void;
    onToggleFavorite: () => void;
    /** Moves focus above the first row. */
    onLeaveTop: () => void;
};

function rowResult(row: Element | null | undefined) {
    return row?.querySelector<HTMLButtonElement>(".chip-result") ?? null;
}

export default function ChipResultRow(props: ChipResultRowProps) {
    const t = useTranslation();
    const { entry } = props;
    const pinned = "badge" in entry;
    const favoriteLabel = t(
        props.favorite ? "chips.removeFavorite" : "chips.addFavorite",
        { name: entry.name },
    );

    return (
        <div className="chip-result-row">
            <button
                type="button"
                className="chip-result"
                data-default={props.isDefault || undefined}
                aria-current={props.selected || undefined}
                aria-disabled={props.disabled}
                tabIndex={props.pending ? -1 : undefined}
                onClick={() => {
                    if (!props.disabled) props.onSelect();
                }}
                onKeyDown={(event) => {
                    if (props.disabled) return;
                    const row = event.currentTarget.parentElement;
                    if (event.key === "ArrowDown") {
                        event.preventDefault();
                        rowResult(row?.nextElementSibling)?.focus();
                    } else if (event.key === "ArrowUp") {
                        event.preventDefault();
                        const previous = rowResult(row?.previousElementSibling);
                        if (previous) previous.focus();
                        else props.onLeaveTop();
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
                    data-pinned={pinned || undefined}
                >
                    {pinned
                        ? t(entry.badge)
                        : t(chipCategoryTag(entry.category))}
                </span>
                <span className="chip-result-check">
                    {props.selected ? (
                        <Check
                            size={15}
                            weight="bold"
                            aria-label={t("chips.selected")}
                        />
                    ) : (
                        props.recent && (
                            <ClockCounterClockwise
                                className="chip-result-recent"
                                size={14}
                                aria-label={t("chips.recent")}
                            />
                        )
                    )}
                </span>
            </button>
            <button
                type="button"
                className="chip-favorite"
                aria-pressed={props.favorite}
                aria-label={favoriteLabel}
                title={favoriteLabel}
                tabIndex={props.pending ? -1 : undefined}
                onClick={props.onToggleFavorite}
            >
                <Star
                    size={14}
                    weight={props.favorite ? "fill" : "regular"}
                    aria-hidden="true"
                />
            </button>
        </div>
    );
}
