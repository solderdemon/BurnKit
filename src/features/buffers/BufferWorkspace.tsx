import {
    FileDashed,
    FloppyDisk,
    FolderOpen,
    Info,
    Warning,
} from "@phosphor-icons/react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
    type Dispatch,
    type SetStateAction,
    useEffect,
    useRef,
    useState,
} from "react";
import { bufferCompatibility, bufferPadding } from "../chip-jobs/chipJobs";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
} from "../../shared/contracts";
import HexView from "./HexView";
import "./buffers.css";

const demoImage: BufferMetadata = {
    id: "image",
    revision: 1,
    source: "sample.bin",
    size: 8 * 1024 * 1024,
    crc32: "B1C3DC4A",
    chipName: null,
    region: "code",
};

export default function BufferWorkspace({
    chip,
    demo,
    modalOpen,
    buffers,
    setBuffers,
    buffer,
    setActive,
}: {
    chip: ChipDetail | null;
    demo: boolean;
    modalOpen: boolean;
    buffers: BufferList;
    setBuffers: Dispatch<SetStateAction<BufferList>>;
    buffer: BufferMetadata | null;
    setActive: (active: keyof BufferList) => void;
}) {
    const [ready, setReady] = useState(demo);
    const [pending, setPending] = useState(false);
    const [status, setStatus] = useState<{ error: boolean; message: string }>();
    const fileAction = useRef(false);
    const openButton = useRef<HTMLButtonElement>(null);
    const saveButton = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        if (demo) return;
        let current = true;
        invoke<BufferList>("list_buffers")
            .then((list) => {
                if (current)
                    setBuffers((existing) => ({
                        ...list,
                        dump: existing.dump ?? list.dump,
                    }));
            })
            .catch((reason) => {
                if (current)
                    setStatus({ error: true, message: String(reason) });
            })
            .finally(() => {
                if (current) setReady(true);
            });

        const unlisten = listen<string>("file-action", ({ payload }) => {
            if (payload === "open-bin") openButton.current?.click();
            if (payload === "save-bin") saveButton.current?.click();
        });
        unlisten.catch((reason) => {
            if (current) setStatus({ error: true, message: String(reason) });
        });
        return () => {
            current = false;
            void unlisten.then(
                (dispose) => dispose(),
                () => {},
            );
        };
    }, [demo, setBuffers]);

    async function runFileAction(action: () => Promise<void>) {
        if (fileAction.current) return;
        fileAction.current = true;
        setPending(true);
        setStatus(undefined);
        try {
            await action();
        } catch (reason) {
            setStatus({ error: true, message: String(reason) });
        } finally {
            fileAction.current = false;
            setPending(false);
        }
    }

    function openImage() {
        void runFileAction(async () => {
            const image = demo
                ? chip?.name === "SST39SF040"
                    ? { ...demoImage, size: 524288, crc32: "D743A794" }
                    : demoImage
                : await invoke<BufferMetadata | null>("open_bin");
            if (!image) return;
            setBuffers((current) => ({ ...current, image }));
            setActive("image");
        });
    }

    function saveBuffer() {
        if (!buffer) return;
        void runFileAction(async () => {
            const { id, revision } = buffer;
            const name = await invoke<string | null>("save_bin", {
                reference: { id, revision },
            });
            if (name) setStatus({ error: false, message: `Saved ${name}.` });
        });
    }

    const blocked = !ready || pending || modalOpen;
    const compatibility =
        buffer && chip ? bufferCompatibility(buffer, chip) : null;
    const padding = buffer && chip ? bufferPadding(buffer, chip) : null;

    return (
        <section className="buffer" aria-label="Memory buffer">
            <div className="buffer-toolbar">
                <fieldset className="buffer-switch" aria-label="Buffer">
                    <button
                        type="button"
                        aria-pressed={buffer?.id === "image"}
                        disabled={!buffers.image}
                        onClick={() => setActive("image")}
                    >
                        Image
                    </button>
                    <button
                        type="button"
                        aria-pressed={buffer?.id === "dump"}
                        disabled={!buffers.dump}
                        onClick={() => setActive("dump")}
                    >
                        Chip dump
                    </button>
                </fieldset>
                <div className="file-actions">
                    <button
                        type="button"
                        className="secondary"
                        ref={openButton}
                        disabled={blocked}
                        title="Open a BIN or JEDEC file (⌘O)"
                        onClick={openImage}
                    >
                        <FolderOpen size={15} aria-hidden="true" />
                        Open Image…
                    </button>
                    <button
                        type="button"
                        className="secondary"
                        ref={saveButton}
                        disabled={
                            blocked ||
                            demo ||
                            !buffer ||
                            buffer.region === "fuses"
                        }
                        title={
                            demo
                                ? "Save is available in the desktop app."
                                : !buffer
                                  ? "Open an image first."
                                  : buffer.region === "fuses"
                                    ? "Fuse maps cannot be saved as BIN files."
                                    : "Save the buffer as a BIN file (⌘S)"
                        }
                        onClick={saveBuffer}
                    >
                        <FloppyDisk size={15} aria-hidden="true" />
                        Save As…
                    </button>
                </div>
            </div>
            {status && (
                <p
                    className={
                        status.error ? "buffer-warning" : "buffer-message"
                    }
                    role={status.error ? "alert" : "status"}
                >
                    {status.error ? (
                        <Warning size={14} aria-hidden="true" />
                    ) : (
                        <Info size={14} aria-hidden="true" />
                    )}
                    {status.message}
                </p>
            )}
            {buffer ? (
                <>
                    <div className="buffer-meta selectable">
                        <strong title={buffer.source}>{buffer.source}</strong>
                        <span>
                            {buffer.size.toLocaleString()}{" "}
                            {buffer.region === "fuses" ? "fuses" : "bytes"}
                        </span>
                        <span>
                            {buffer.region === "code"
                                ? "Code"
                                : "JEDEC fuse map (one bit per byte)"}
                        </span>
                        <span>
                            CRC-32 <code>{buffer.crc32}</code>
                        </span>
                    </div>
                    {compatibility && (
                        <p className="buffer-warning" role="status">
                            <Warning size={14} aria-hidden="true" />
                            {compatibility}
                        </p>
                    )}
                    {!compatibility && padding && (
                        <p className="buffer-message" role="status">
                            <Info size={14} aria-hidden="true" />
                            {padding}
                        </p>
                    )}
                    <HexView
                        key={`${buffer.id}-${buffer.revision}`}
                        buffer={buffer}
                        demo={demo}
                    />
                </>
            ) : (
                <div className="empty-state">
                    {ready ? (
                        <>
                            <FileDashed
                                size={40}
                                weight="thin"
                                aria-hidden="true"
                            />
                            <strong>No image loaded</strong>
                            <p>
                                Open a BIN or JEDEC file, or read a chip to view
                                its contents.
                            </p>
                            <button
                                type="button"
                                className="secondary"
                                disabled={blocked}
                                onClick={openImage}
                            >
                                Open Image…
                            </button>
                        </>
                    ) : (
                        <p>Loading buffers…</p>
                    )}
                </div>
            )}
        </section>
    );
}
