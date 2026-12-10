import { Channel, invoke } from "@tauri-apps/api/core";

export type AlgorithmStatus = {
    /** When `algorithm.xml` was written, or `null` while it is missing. */
    installedUnixMs: number | null;
};

export type InstallProgress =
    | {
          kind: "download";
          archive: string;
          received: number;
          total: number | null;
      }
    | { kind: "extract"; archive: string; done: number; total: number };

const demoStatus: AlgorithmStatus = { installedUnixMs: Date.UTC(2026, 10, 2) };

export function loadAlgorithmStatus(demo: boolean) {
    return demo
        ? Promise.resolve(demoStatus)
        : invoke<AlgorithmStatus>("algorithm_status");
}

/**
 * Downloads the XGPro installers, or with `fromFiles` takes the ones the
 * user picks. Resolves to `null` when the pick is cancelled.
 */
export function installAlgorithms(
    demo: boolean,
    fromFiles: boolean,
    title: string,
    filter: string,
    onProgress: (progress: InstallProgress) => void,
) {
    if (demo) {
        return Promise.resolve<AlgorithmStatus | null>({
            installedUnixMs: Date.now(),
        });
    }
    const channel = new Channel<InstallProgress>();
    channel.onmessage = onProgress;
    return invoke<AlgorithmStatus | null>("install_algorithms", {
        fromFiles,
        title,
        filter,
        onProgress: channel,
    });
}
