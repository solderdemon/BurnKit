import { isTauri } from "@tauri-apps/api/core";
import { useEffect, useRef } from "react";
import type { Activity } from "../activity/StatusBar";
import { listenFileActions } from "../buffers/bufferClient";
import { rememberOptions, savedOptions } from "../chip-jobs/programOptions";
import type {
    BufferList,
    ChipDetail,
    ConfigValue,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import { openProject, projectChip, saveProject } from "./projectClient";

/**
 * Open Project and Save Project from the File menu. A project holds the
 * chip, the last image of each of its regions, the steps of Program, and
 * the configuration words to write.
 */
export function useProjectFiles({
    demo,
    busy,
    chip,
    plannedConfig,
    record,
    onOpened,
}: {
    demo: boolean;
    busy: boolean;
    chip: ChipDetail | null;
    /** The configuration words the editor proposes for `chip`. */
    plannedConfig: ConfigValue[] | null;
    record: (title: string, detail: string, state: Activity["state"]) => void;
    onOpened: (
        chip: ChipDetail,
        buffers: BufferList,
        config: ConfigValue[] | null,
    ) => void;
}) {
    const t = useTranslation();
    const running = useRef(false);
    // The menu listener stays for the app's life and reads the latest state.
    const latest = useRef({ busy, chip, plannedConfig, record, onOpened, t });
    latest.current = { busy, chip, plannedConfig, record, onOpened, t };

    useEffect(() => {
        if (demo || !isTauri()) return;

        async function run(action: "open-project" | "save-project") {
            const { busy, chip, plannedConfig, record, onOpened, t } =
                latest.current;
            const title = t(
                action === "open-project" ? "project.open" : "project.save",
            ).replace("…", "");
            if (busy) {
                record(title, t("project.busy"), "error");
                return;
            }
            if (running.current) return;
            running.current = true;
            try {
                if (action === "save-project") {
                    if (!chip) {
                        record(title, t("project.selectChipFirst"), "error");
                        return;
                    }
                    const name = await saveProject(
                        {
                            chip: chip.name,
                            program: savedOptions(),
                            config: chip.configuration ? plannedConfig : null,
                        },
                        t("project.saveTitle"),
                        t("project.filter"),
                    );
                    if (name) record(title, name, "success");
                } else {
                    const opened = await openProject(
                        t("project.openTitle"),
                        t("project.filter"),
                    );
                    if (!opened) return;
                    const detail = await projectChip(opened.chip);
                    if (opened.program) rememberOptions(opened.program);
                    onOpened(detail, opened.buffers, opened.config);
                    record(title, opened.name, "success");
                }
            } catch (reason) {
                record(title, t(String(reason)), "error");
            } finally {
                running.current = false;
            }
        }

        const unlisten = listenFileActions((action) => {
            if (action === "open-project" || action === "save-project")
                void run(action);
        });
        return () => {
            void unlisten.then(
                (dispose) => dispose(),
                () => {},
            );
        };
    }, [demo]);
}
