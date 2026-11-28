import { invoke } from "@tauri-apps/api/core";
import type {
    CatalogEntry,
    ChipCategory,
    ChipDetail,
} from "../../shared/contracts";
import { demoChip, demoEntries } from "./demoCatalog";

export function matchesSearch(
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

export async function searchCatalog(
    demo: boolean,
    query: string,
    category: ChipCategory | null,
) {
    return demo
        ? demoEntries.filter((entry) => matchesSearch(entry, query, category))
        : invoke<CatalogEntry[]>("search_catalog", { query, category });
}

export async function chipDetail(demo: boolean, entry: CatalogEntry) {
    return demo
        ? demoChip(entry)
        : invoke<ChipDetail>("chip_detail", { name: entry.name });
}
