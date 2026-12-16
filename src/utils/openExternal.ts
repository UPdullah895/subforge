import { isTauri } from "../api/client";

/** Opens a link in the user's default browser (desktop) or a new tab (web UI). */
export async function openExternal(url: string): Promise<void> {
  if (isTauri()) {
    const { openUrl } = await import("@tauri-apps/plugin-opener");
    await openUrl(url);
  } else {
    window.open(url, "_blank", "noopener");
  }
}

/** Opens a local file with the operating system's default application. */
export async function openPath(path: string): Promise<void> {
  if (!isTauri()) return;
  const { openPath: open } = await import("@tauri-apps/plugin-opener");
  await open(path);
}


/** Reveals a file in the system file manager (selects it when supported). */
export async function revealPath(path: string): Promise<void> {
  if (!isTauri()) return;
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
  await revealItemInDir(path);
}
