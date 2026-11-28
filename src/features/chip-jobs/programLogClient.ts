import { invoke } from "@tauri-apps/api/core";

export async function saveProgramLog(
    demo: boolean,
    contents: string,
    title: string,
    filter: string,
) {
    if (!demo)
        return invoke<boolean>("save_program_log", { contents, title, filter });

    const url = URL.createObjectURL(
        new Blob([contents], { type: "text/plain" }),
    );
    const link = document.createElement("a");
    link.href = url;
    link.download = "burnkit-program.log";
    link.click();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    return false;
}
