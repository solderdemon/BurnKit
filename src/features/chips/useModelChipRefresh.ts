import { useEffect, useRef } from "react";
import type { ChipDetail } from "../../shared/contracts";
import { chipDetail } from "./catalogClient";

// Chip details and capabilities depend on the connected programmer model.
// Reload the selected chip when the model changes, and drop it when the new
// model's catalog does not list it.
export function useModelChipRefresh(
    demo: boolean,
    programmerModel: string | null,
    chip: ChipDetail | null,
    setChip: (chip: ChipDetail | null) => void,
) {
    const selected = useRef(chip);
    selected.current = chip;

    useEffect(() => {
        const current = selected.current;
        if (demo || !current || current.programmerModel === programmerModel)
            return;
        let active = true;
        const { name, manufacturer, support } = current;
        chipDetail(demo, { name, manufacturer, category: "other", support })
            .then((detail) => {
                if (active && selected.current?.name === detail.name)
                    setChip(detail);
            })
            .catch(() => {
                if (active && selected.current?.name === current.name)
                    setChip(null);
            });
        return () => {
            active = false;
        };
    }, [demo, programmerModel, setChip]);
}
