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
        dialog
            ?.querySelector<HTMLInputElement>('input[type="search"]')
            ?.focus();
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
            onCancel={(event) => {
                event.preventDefault();
                onClose();
            }}
        >
            {children}
        </dialog>
    );
}
