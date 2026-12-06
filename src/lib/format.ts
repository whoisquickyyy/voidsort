export function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const k = 1024;
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), units.length - 1);
  const val = bytes / Math.pow(k, i);
  return `${val < 10 && i > 0 ? val.toFixed(2) : val.toFixed(1)} ${units[i]}`;
}

export function basename(fullPath: string): string {
  const normalized = fullPath.replace(/\\/g, "/");
  const parts = normalized.split("/").filter(Boolean);
  return parts[parts.length - 1] ?? fullPath;
}

export function relativeToRoot(fullPath: string, rootDir: string): string {
  const normFull = fullPath.replace(/\\/g, "/");
  const normRoot = rootDir.replace(/\\/g, "/").replace(/\/+$/, "");
  if (normFull.toLowerCase().startsWith(normRoot.toLowerCase() + "/")) {
    return "./" + normFull.slice(normRoot.length + 1);
  }
  return fullPath;
}

export function formatTimeShort(iso: string): string {
  try {
    const d = new Date(iso);
    return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
  } catch {
    return iso;
  }
}
