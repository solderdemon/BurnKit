import { invoke } from "@tauri-apps/api/core";
import type {
    BufferList,
    ChipDetail,
    ConfigValue,
    ProgramOptions,
} from "../../shared/contracts";

export type ProjectContents = {
    chip: string;
    program: ProgramOptions | null;
    config: ConfigValue[] | null;
};

export type OpenedProject = ProjectContents & {
    /** The project's file name. */
    name: string;
    buffers: BufferList;
};

/** Saves the chip's images with `contents`. Returns the file name, or null when cancelled. */
export function saveProject(
    request: ProjectContents,
    title: string,
    filter: string,
) {
    return invoke<string | null>("save_project", { request, title, filter });
}

/** Opens a project, replacing every region's image. Null when cancelled. */
export function openProject(title: string, filter: string) {
    return invoke<OpenedProject | null>("open_project", { title, filter });
}

export function projectChip(name: string) {
    return invoke<ChipDetail>("chip_detail", { name });
}
