import { type ReactNode, useEffect, useRef } from "react";

export default function WorkspaceDialog({
    titleId,
    onClose,
    children,
    className = "dialog",
}: {
    titleId: string;
    onClose: () => void;
    children: ReactNode;
    className?: string;
}) {
    const ref = useRef<HTMLDialogElement>(null);
    useEffect(() => {
        const dialog = ref.current;
        const previousFocus = document.activeElement;
        dialog?.showModal();
        const search = dialog?.querySelector<HTMLInputElement>(
            'input[type="search"]',
        );
        search?.focus();
        search?.select();
        return () => {
            dialog?.close();
            if (previousFocus instanceof HTMLElement) previousFocus.focus();
        };
    }, []);

    return (
        <dialog
            ref={ref}
            className={className}
            aria-labelledby={titleId}
            onKeyDown={(event) => {
                if (event.key === "Escape") {
                    event.preventDefault();
                    onClose();
                }
            }}
            onMouseDown={(event) => {
                // A press on the backdrop targets the dialog element itself.
                if (event.target !== event.currentTarget) return;
                const box = event.currentTarget.getBoundingClientRect();
                const inside =
                    event.clientX >= box.left &&
                    event.clientX <= box.right &&
                    event.clientY >= box.top &&
                    event.clientY <= box.bottom;
                if (!inside) onClose();
            }}
            onCancel={(event) => {
                event.preventDefault();
                onClose();
            }}
        >
            {children}
        </dialog>
    );
}
