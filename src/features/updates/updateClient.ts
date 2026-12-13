import { getVersion } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";
import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";

export const releasesUrl = "https://github.com/solderdemon/BurnKit/releases";

/** Bytes received out of the total, which the server may not announce. */
export type DownloadProgress = { received: number; total: number | null };

export type AvailableUpdate = {
    version: string;
    currentVersion: string;
    /** Downloads, verifies, and installs the update, then restarts BurnKit. */
    install: (
        onProgress: (progress: DownloadProgress) => void,
    ) => Promise<void>;
};

const demoVersion = "0.3.0";

/** Whether this build can replace itself: the desktop app, not the web preview. */
export function canUpdate(demo: boolean) {
    return demo || isTauri();
}

export function currentVersion(demo: boolean): Promise<string> {
    return demo || !isTauri() ? Promise.resolve(demoVersion) : getVersion();
}

export async function findUpdate(
    demo: boolean,
): Promise<AvailableUpdate | null> {
    if (demo) return demoUpdate();
    const update = await check();
    if (!update) return null;
    return {
        version: update.version,
        currentVersion: update.currentVersion,
        async install(onProgress) {
            let received = 0;
            let total: number | null = null;
            await update.downloadAndInstall((event) => {
                if (event.event === "Started") {
                    total = event.data.contentLength ?? null;
                } else if (event.event === "Progress") {
                    received += event.data.chunkLength;
                }
                onProgress({ received, total });
            });
            // The Windows installer closes BurnKit itself and starts the new one.
            await relaunch();
        },
    };
}

function demoUpdate(): Promise<AvailableUpdate> {
    return new Promise((resolve) =>
        setTimeout(
            () =>
                resolve({
                    version: "0.4.0",
                    currentVersion: demoVersion,
                    async install(onProgress) {
                        const total = 12 << 20;
                        for (let received = 0; received <= total; ) {
                            onProgress({ received, total });
                            await new Promise((done) => setTimeout(done, 60));
                            received += 1 << 20;
                        }
                        throw new Error("Demo mode does not install updates.");
                    },
                }),
            400,
        ),
    );
}
