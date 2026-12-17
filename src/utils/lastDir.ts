const LAST_DIR_KEY = "subforge.lastDir";

export function lastDirectory(): string | undefined {
  try {
    return localStorage.getItem(LAST_DIR_KEY) ?? undefined;
  } catch {
    return undefined;
  }
}

export function rememberPath(path: string): void {
  try {
    const cleaned = path.replace(/[\\/]+$/, "");
    const index = Math.max(cleaned.lastIndexOf("/"), cleaned.lastIndexOf("\\"));
    if (index > 0) localStorage.setItem(LAST_DIR_KEY, cleaned.slice(0, index));
  } catch {
    // Remembering the folder is best-effort.
  }
}
