import { memo } from "react";
import type { HexWindow } from "./useHexWindow";

export const bytesPerRow = 16;
export const rowHeight = 22;

export function hex(value: number, width = 2) {
    return value.toString(16).toUpperCase().padStart(width, "0");
}

/** "same", "diff", or "absent" (the other buffer ends before this byte). */
export function byteState(window: HexWindow, address: number) {
    const other = window.other;
    if (!other) return undefined;
    const index = address - window.offset;
    if (index >= other.length) return "absent";
    return other[index] === window.bytes[index] ? undefined : "diff";
}

const ascii = (byte: number) =>
    byte >= 32 && byte <= 126 ? String.fromCharCode(byte) : ".";

/** One 16-byte row: address, bytes in two groups of eight, and ASCII. */
export const HexRow = memo(function HexRow({
    address,
    window,
    count,
    selected,
    otherTitle,
}: {
    address: number;
    window: HexWindow | undefined;
    count: number;
    /** The selected address when it is in this row. */
    selected: number | null;
    otherTitle: (value: number | null) => string;
}) {
    const start = address - (window?.offset ?? 0);
    const loaded =
        window && start >= 0 && start + count <= window.bytes.length
            ? window
            : null;
    const cells = (render: (byte: number, at: number) => string) =>
        loaded
            ? Array.from({ length: count }, (_, index) => {
                  const at = address + index;
                  const byte = loaded.bytes[start + index];
                  const state = byteState(loaded, at);
                  const other =
                      state === "diff" && loaded.other
                          ? loaded.other[start + index]
                          : null;
                  return (
                      <span
                          key={at}
                          className="hex-byte"
                          data-address={at}
                          data-state={state}
                          data-selected={at === selected || undefined}
                          aria-description={
                              state ? otherTitle(other) : undefined
                          }
                          data-tooltip={state ? otherTitle(other) : undefined}
                      >
                          {render(byte, at)}
                      </span>
                  );
              })
            : null;
    const bytes = cells((byte) => hex(byte));
    return (
        <tr style={{ height: rowHeight }}>
            <th scope="row">{hex(address, 8)}</th>
            <td>
                {bytes
                    ? bytes.flatMap((cell, index) =>
                          index === 0
                              ? [cell]
                              : [index === 8 ? "  " : " ", cell],
                      )
                    : "…"}
            </td>
            <td>{cells((byte) => ascii(byte))}</td>
        </tr>
    );
});
