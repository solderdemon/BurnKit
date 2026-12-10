import { type Dispatch, type SetStateAction, useRef, useState } from "react";
import type {
    BufferList,
    BufferMetadata,
    ChipDetail,
    ImportPreview,
    MemoryRegion,
    OpenOutcome,
} from "../../shared/contracts";
import { useTranslation } from "../../shared/i18n";
import {
    cancelImport,
    confirmImport,
    type DemoImage,
    openDroppedImage,
    openImage as openBufferImage,
    saveBuffer as saveBufferFile,
} from "./bufferClient";
import type { SaveFormat } from "./imageLayout";

const saveFilters: Record<SaveFormat, string> = {
    bin: "app.rawBinary",
    intelHex: "app.intelHexFiles",
    sRecord: "app.sRecordFiles",
};

/**
 * Open, preview, and save flows for the image buffer. Only one file action
 * runs at a time; a simple file loads at once, anything else waits in
 * `preview` until the user confirms or cancels it.
 */
export function useImageFiles({
    demo,
    chip,
    region,
    setBuffers,
    setActive,
}: {
    demo: DemoImage | null;
    chip: ChipDetail | null;
    /** The region a file is opened for. */
    region: MemoryRegion;
    setBuffers: Dispatch<SetStateAction<BufferList>>;
    setActive: (active: keyof BufferList) => void;
}) {
    const t = useTranslation();
    const [pending, setPending] = useState(false);
    const [status, setStatus] = useState<{ error: boolean; message: string }>();
    const [preview, setPreview] = useState<
        (ImportPreview & { region: MemoryRegion }) | null
    >(null);
    const [previewError, setPreviewError] = useState<string | null>(null);
    const [saving, setSaving] = useState<BufferMetadata | null>(null);
    const fileAction = useRef(false);
    /** What to do with the image being opened, once it is loaded. */
    const afterOpen = useRef<((image: BufferMetadata) => void) | undefined>(
        undefined,
    );

    async function runFileAction(
        action: () => Promise<void>,
        onError = (message: string) => setStatus({ error: true, message }),
    ) {
        if (fileAction.current) return;
        fileAction.current = true;
        setPending(true);
        setStatus(undefined);
        try {
            await action();
        } catch (reason) {
            onError(String(reason));
        } finally {
            fileAction.current = false;
            setPending(false);
        }
    }

    function showImage(image: BufferMetadata) {
        setBuffers((current) => ({ ...current, image }));
        setActive("image");
        const onLoaded = afterOpen.current;
        afterOpen.current = undefined;
        onLoaded?.(image);
    }

    function showOutcome(outcome: OpenOutcome | null) {
        if (outcome?.kind === "loaded") showImage(outcome.buffer);
        if (outcome?.kind === "preview") {
            setPreviewError(null);
            setPreview({ ...outcome.preview, region });
        }
    }

    function openImage(onLoaded?: (image: BufferMetadata) => void) {
        void runFileAction(async () => {
            afterOpen.current = onLoaded;
            showOutcome(
                await openBufferImage(
                    demo,
                    chip,
                    region,
                    t("app.openImageTitle"),
                    t("app.firmwareImages"),
                ),
            );
        });
    }

    /** Opens the file dropped on the window, like a file from the dialog. */
    function openDropped() {
        void runFileAction(async () => {
            afterOpen.current = undefined;
            showOutcome(await openDroppedImage(region));
        });
    }

    function confirmPreview(baseAddress: number) {
        if (!preview) return;
        setPreviewError(null);
        void runFileAction(
            async () => {
                showImage(
                    await confirmImport(
                        demo !== null,
                        preview,
                        baseAddress,
                        preview.region,
                    ),
                );
                setPreview(null);
            },
            (message) => setPreviewError(message),
        );
    }

    function cancelPreview() {
        if (!preview) return;
        const current = preview;
        setPreview(null);
        afterOpen.current = undefined;
        void cancelImport(demo !== null, current).catch((reason) =>
            setStatus({ error: true, message: String(reason) }),
        );
    }

    function saveImage(format: SaveFormat) {
        const buffer = saving;
        setSaving(null);
        if (!buffer) return;
        void runFileAction(async () => {
            const name = await saveBufferFile(
                buffer,
                format,
                t("app.saveImageTitle"),
                t(saveFilters[format]),
            );
            if (name)
                setStatus({
                    error: false,
                    message: t("buffers.saved", { name }),
                });
        });
    }

    return {
        pending,
        status,
        setStatus,
        preview,
        previewError,
        saving,
        openImage,
        openDropped,
        confirmPreview,
        cancelPreview,
        startSave: setSaving,
        saveImage,
    };
}
