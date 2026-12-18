export function formatBytes(bytes: number, isDir: boolean): string {
  if (isDir) {
    return "Folder";
  }
  if (bytes === 0) {
    return "0 B";
  }
  const units = ["B", "KB", "MB", "GB", "TB"];
  let val = bytes;
  let idx = 0;
  while (val >= 1024 && idx < units.length - 1) {
    val /= 1024;
    idx += 1;
  }
  const decimals = idx === 0 ? 0 : val >= 100 ? 0 : 1;
  return `${val.toFixed(decimals)}\u00A0${units[idx]}`;
}

export function formatTimestamp(epochSeconds: number): string {
  if (!epochSeconds) {
    return "Unknown";
  }
  const dt = new Date(epochSeconds * 1000);
  const now = new Date();
  const sameDay =
    dt.getFullYear() === now.getFullYear() &&
    dt.getMonth() === now.getMonth() &&
    dt.getDate() === now.getDate();

  if (sameDay) {
    return dt.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }
  return dt.toLocaleDateString([], {
    year: "numeric",
    month: "short",
    day: "2-digit",
  });
}

export function formatCount(value: number): string {
  return value.toLocaleString();
}
