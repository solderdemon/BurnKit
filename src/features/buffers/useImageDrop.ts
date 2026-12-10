import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";
import { listenImageDrops } from "./bufferClient";

/**
 * Opens an image file dropped on the window. Returns whether a file is
 * being dragged over it, for the drop overlay. A drop while `blocked`, or
 * in demo mode or outside the desktop app, is ignored.
 */
export function useImageDrop({
    demo,
    blocked,
    onDrop,
    onError,
}: {
    demo: boolean;
    blocked: boolean;
    onDrop: () => void;
    onError: (message: string) => void;
}) {
    const [dragging, setDragging] = useState(false);
    // The listeners stay for the workspace's life and read the latest state.
    const latest = useRef({ blocked, onDrop, onError });
    latest.current = { blocked, onDrop, onError };

    useEffect(() => {
        if (demo || !isTauri()) return;
        const listeners = [
            getCurrentWebview().onDragDropEvent(({ payload }) =>
                setDragging(
                    payload.type === "enter" || payload.type === "over",
                ),
            ),
            listenImageDrops((count) => {
                const { blocked, onDrop, onError } = latest.current;
                if (blocked) return;
                if (count === 1) onDrop();
                else onError("buffers.dropOneFile");
            }),
        ];
        return () => {
            for (const listener of listeners)
                void listener.then(
                    (dispose) => dispose(),
                    () => {},
                );
        };
    }, [demo]);

    return dragging && !blocked;
}
