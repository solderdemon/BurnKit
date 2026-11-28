import { useEffect, useRef, useState } from "react";
import type { BufferList, BufferMetadata } from "../../shared/contracts";
import type { DifferenceJump } from "./compare/compareClient";
import type { Reveal } from "./hex/HexPage";

/**
 * The selection and scroll requests for the hex view. Flipping between the
 * image and the dump keeps the same address at the top of the view, and
 * ⌘G / ⇧⌘G (Ctrl elsewhere) step through the differences.
 */
export function useBufferNavigation({
    buffers,
    buffer,
    setActive,
    setSelection,
    selection,
    shortcutsEnabled,
    jump,
}: {
    buffers: BufferList;
    buffer: BufferMetadata | null;
    setActive: (active: keyof BufferList) => void;
    selection: number | null;
    setSelection: (address: number | null) => void;
    shortcutsEnabled: boolean;
    jump: (
        from: number | null,
        forward: boolean,
    ) => Promise<DifferenceJump | null>;
}) {
    const [reveal, setReveal] = useState<Reveal | null>(null);
    const topAddress = useRef(0);
    const nonce = useRef(0);

    function request(address: number, align: Reveal["align"]) {
        nonce.current += 1;
        setReveal({ address, align, nonce: nonce.current });
    }

    function select(address: number, align?: Reveal["align"]) {
        setSelection(address);
        if (align) request(address, align);
    }

    function flip(target: keyof BufferList) {
        if (target === buffer?.id || !buffers[target]) return;
        request(topAddress.current, "top");
        setActive(target);
    }

    async function step(forward: boolean) {
        if (!buffer) return;
        const result = await jump(selection, forward);
        if (!result) return;
        // A difference past the end of the shorter buffer is shown in the other one.
        if (result.start >= buffer.size) {
            const other = buffer.id === "image" ? "dump" : "image";
            if (!buffers[other]) return;
            setActive(other);
        }
        select(result.start, "center");
    }

    const stepRef = useRef(step);
    stepRef.current = step;
    useEffect(() => {
        if (!shortcutsEnabled) return;
        function shortcuts(event: KeyboardEvent) {
            if (
                (event.metaKey || event.ctrlKey) &&
                event.key.toLowerCase() === "g"
            ) {
                event.preventDefault();
                void stepRef.current(!event.shiftKey);
            }
        }
        window.addEventListener("keydown", shortcuts);
        return () => window.removeEventListener("keydown", shortcuts);
    }, [shortcutsEnabled]);

    return {
        reveal,
        select,
        flip,
        step,
        onTopAddress: (address: number) => {
            topAddress.current = address;
        },
    };
}
