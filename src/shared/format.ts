export const hex = (value: number, width: number) =>
    `0x${value.toString(16).toUpperCase().padStart(width, "0")}`;
export const size = (bytes: number, byteLabel = "bytes") =>
    bytes >= 1048576
        ? `${bytes / 1048576} MiB`
        : bytes >= 1024
          ? `${bytes / 1024} KiB`
          : `${bytes} ${byteLabel}`;
