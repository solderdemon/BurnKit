import { useTranslation } from "../../shared/i18n";
import {
    FileDashed,
    FloppyDisk,
    FolderOpen,
    Info,
    Warning,
} from "@phosphor-icons/react";
import {
    type Dispatch,
    type SetStateAction,
    useEffect,
    useRef,
    useState,
} from "react";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
} from "../../shared/contracts";
import { bufferCompatibility, bufferPadding } from "../chip-jobs/chipJobs";
import {
    listBuffers,
    listenFileActions,
    openImage as openBufferImage,
    saveBuffer as saveBufferFile,
} from "./bufferClient";
import HexView from "./HexView";
import "./buffers.css";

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
    const t = useTranslation();
    const [ready, setReady] = useState(demo);
    const [pending, setPending] = useState(false);
    const [status, setStatus] = useState<{ error: boolean; message: string }>();
    const fileAction = useRef(false);
    const openButton = useRef<HTMLButtonElement>(null);
    const saveButton = useRef<HTMLButtonElement>(null);

    useEffect(() => {
        if (demo) return;
        let current = true;
        listBuffers()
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

        const unlisten = listenFileActions((payload) => {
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
            const image = await openBufferImage(
                demo,
                chip,
                t("app.openImageTitle"),
                t("app.firmwareImages"),
            );
            if (!image) return;
            setBuffers((current) => ({ ...current, image }));
            setActive("image");
        });
    }

    function saveBuffer() {
        if (!buffer) return;
        void runFileAction(async () => {
            const name = await saveBufferFile(
                buffer,
                t("app.saveBinTitle"),
                t("app.rawBinary"),
            );
            if (name)
                setStatus({
                    error: false,
                    message: t("buffers.saved", { name }),
                });
        });
    }

    const blocked = !ready || pending || modalOpen;
    const compatibility =
        buffer && chip ? bufferCompatibility(buffer, chip, t) : null;
    const padding = buffer && chip ? bufferPadding(buffer, chip, t) : null;

    return (
        <section className="buffer" aria-label={t("buffers.memoryBuffer")}>
            <div className="buffer-toolbar">
                <fieldset
                    className="buffer-switch"
                    aria-label={t("buffers.buffer")}
                >
                    <button
                        type="button"
                        aria-pressed={buffer?.id === "image"}
                        disabled={!buffers.image}
                        onClick={() => setActive("image")}
                    >
                        {t("buffers.image")}
                    </button>
                    <button
                        type="button"
                        aria-pressed={buffer?.id === "dump"}
                        disabled={!buffers.dump}
                        onClick={() => setActive("dump")}
                    >
                        {t("buffers.chipDump")}
                    </button>
                </fieldset>
                <div className="file-actions">
                    <button
                        type="button"
                        className="secondary"
                        ref={openButton}
                        disabled={blocked}
                        title={t("buffers.openImageShortcut")}
                        onClick={openImage}
                    >
                        <FolderOpen size={15} aria-hidden="true" />
                        {t("buffers.openImage")}
                    </button>
                    <button
                        type="button"
                        className="secondary"
                        ref={saveButton}
                        disabled={
                            blocked ||
                            demo ||
                            !buffer ||
                            buffer.region === t("buffers.fuses")
                        }
                        title={
                            demo
                                ? t("buffers.saveIsAvailableInThe")
                                : !buffer
                                  ? t("buffers.openAnImageFirst")
                                  : buffer.region === t("buffers.fuses")
                                    ? t(
                                          "Fuse maps cannot be saved as BIN files.",
                                      )
                                    : t("buffers.saveTheBufferAsA")
                        }
                        onClick={saveBuffer}
                    >
                        <FloppyDisk size={15} aria-hidden="true" />
                        {t("buffers.saveAs")}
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
                    {t(status.message)}
                </p>
            )}
            {buffer ? (
                <>
                    <div className="buffer-meta selectable">
                        <strong title={buffer.source}>{buffer.source}</strong>
                        <span>
                            {buffer.size.toLocaleString()}{" "}
                            {buffer.region === t("buffers.fuses")
                                ? t("buffers.fuses")
                                : t("buffers.bytes")}
                        </span>
                        <span>
                            {buffer.region === "code"
                                ? t("buffers.code")
                                : t("buffers.jedecFuseMapOneBit")}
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
                            <strong>{t("buffers.noImageLoaded")}</strong>
                            <p>
                                {t(
                                    "Open a BIN or JEDEC file, or read a chip to view its contents.",
                                )}
                            </p>
                            <button
                                type="button"
                                className="secondary"
                                disabled={blocked}
                                onClick={openImage}
                            >
                                {t("buffers.openImage")}
                            </button>
                        </>
                    ) : (
                        <p>{t("buffers.loadingBuffers")}</p>
                    )}
                </div>
            )}
        </section>
    );
}
