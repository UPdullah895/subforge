import { defineStore } from "pinia";
import { apiInvoke, isTauri } from "../api/client";
import { openExternal } from "../utils/openExternal";

// Two ways an update can reach a user, decided by where the app was installed:
//  - "install": Tauri's signed updater replaces the bundle in place. Works for
//    the Windows installer, macOS .app and the Linux AppImage.
//  - "download": the install belongs to a package manager (deb/rpm/AUR), so the
//    app only links to the release page and never writes over those files.
// The GitHub REST check stays as the fallback for the web UI served by `server/`
// and for a desktop build that cannot reach its updater endpoint yet.
export const LATEST_RELEASE_API =
  "https://api.github.com/repos/UPdullah895/subforge/releases/latest";
export const RELEASES_PAGE = "https://github.com/UPdullah895/subforge/releases/latest";

const STORAGE_KEY = "subforge.update";
const CHECK_INTERVAL_MS = 24 * 60 * 60 * 1000;

export type UpdateMode = "install" | "download";
export type UpdatePhase = "idle" | "downloading" | "installing" | "ready";

export interface AvailableUpdate {
  version: string;
  url: string;
  mode: UpdateMode;
  notes?: string;
}

interface StoredState {
  lastCheck: number;
  dismissed: string | null;
}

/** The slice of `@tauri-apps/plugin-updater`'s Update object we actually use. */
interface PendingUpdate {
  downloadAndInstall: (
    onEvent: (event: {
      event: "Started" | "Progress" | "Finished";
      data: { contentLength?: number; chunkLength?: number };
    }) => void
  ) => Promise<void>;
}

let pendingUpdate: PendingUpdate | null = null;

/**
 * localStorage is absent in a sandboxed webview or a non-DOM runtime, and that is not an
 * error. Prefer `window.localStorage`: under Node (tests) `globalThis.localStorage` can be a
 * stub that shadows the DOM one.
 */
function storage(): Storage | null {
  // `window` first: Node also defines a `localStorage` global that is unavailable unless
  // started with --localstorage-file, and touching it warns on stderr.
  try {
    const fromWindow = (globalThis as { window?: Window }).window?.localStorage;
    if (fromWindow) return fromWindow;
  } catch {
    // Sandboxed webview: fall back to the bare global.
  }
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function readState(): StoredState {
  try {
    const raw = storage()?.getItem(STORAGE_KEY) ?? null;
    if (!raw) return { lastCheck: 0, dismissed: null };
    const parsed = JSON.parse(raw) as Partial<StoredState>;
    return {
      lastCheck: typeof parsed.lastCheck === "number" ? parsed.lastCheck : 0,
      dismissed: typeof parsed.dismissed === "string" ? parsed.dismissed : null,
    };
  } catch {
    return { lastCheck: 0, dismissed: null };
  }
}

function writeState(state: StoredState): void {
  try {
    storage()?.setItem(STORAGE_KEY, JSON.stringify(state));
  } catch {
    // Private mode or a sandboxed webview: the throttling is a nicety, not a requirement.
  }
}

interface ParsedVersion {
  core: number[];
  pre: string[];
}

/** Parses `v1.2.3`, `1.2.3-beta.1`, `1.2` — returns null when it is not a version at all. */
export function parseVersion(value: string): ParsedVersion | null {
  const trimmed = value.trim().replace(/^v/i, "").split("+")[0];
  if (!trimmed) return null;
  const dash = trimmed.indexOf("-");
  const corePart = dash === -1 ? trimmed : trimmed.slice(0, dash);
  const prePart = dash === -1 ? "" : trimmed.slice(dash + 1);
  const core = corePart.split(".").map((part) => Number(part));
  if (!core.length || core.some((n) => !Number.isInteger(n) || n < 0)) return null;
  return { core, pre: prePart ? prePart.split(".") : [] };
}

function comparePreRelease(a: string[], b: string[]): number {
  // A release without a pre-release suffix is newer than any pre-release of the same core.
  if (!a.length && !b.length) return 0;
  if (!a.length) return 1;
  if (!b.length) return -1;
  const len = Math.max(a.length, b.length);
  for (let i = 0; i < len; i += 1) {
    if (a[i] === undefined) return -1;
    if (b[i] === undefined) return 1;
    const aNum = /^\d+$/.test(a[i]);
    const bNum = /^\d+$/.test(b[i]);
    if (aNum && bNum) {
      const diff = Number(a[i]) - Number(b[i]);
      if (diff !== 0) return diff < 0 ? -1 : 1;
    } else if (aNum !== bNum) {
      // Numeric identifiers are older than alphanumeric ones (semver §11).
      return aNum ? -1 : 1;
    } else if (a[i] !== b[i]) {
      return a[i] < b[i] ? -1 : 1;
    }
  }
  return 0;
}

/** 1 when `a` is newer than `b`, -1 when older, 0 when equal (unparsable values compare as 0). */
export function compareVersions(a: string, b: string): number {
  const left = parseVersion(a);
  const right = parseVersion(b);
  if (!left || !right) return 0;
  const len = Math.max(left.core.length, right.core.length);
  for (let i = 0; i < len; i += 1) {
    const diff = (left.core[i] ?? 0) - (right.core[i] ?? 0);
    if (diff !== 0) return diff < 0 ? -1 : 1;
  }
  return comparePreRelease(left.pre, right.pre);
}

export function isNewer(candidate: string, current: string): boolean {
  return compareVersions(candidate, current) > 0;
}

function currentAppVersion(): string {
  // Injected by Vite (see vite.config.ts); the fallback keeps a plain `vite preview` working.
  return typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "0.0.0";
}

/** How this installation can take an update; the backend knows about AppImage vs deb/rpm. */
async function updateSupport(): Promise<UpdateMode> {
  if (!isTauri()) return "download";
  try {
    return await apiInvoke<UpdateMode>("update_support");
  } catch {
    return "download";
  }
}

export const useUpdateStore = defineStore("update", {
  state: () => ({
    currentVersion: currentAppVersion(),
    checking: false,
    available: null as AvailableUpdate | null,
    lastError: null as string | null,
    /** Where an in-app install got to. `idle` also means "nothing started yet". */
    phase: "idle" as UpdatePhase,
    downloaded: 0,
    total: null as number | null,
    /** When the last check actually completed (null = never this session). */
    checkedAt: null as number | null,
  }),

  getters: {
    /** True when a newer release is known and the user has not dismissed it. */
    hasUpdate: (state) => state.available !== null,
    /** 0–100 while downloading, null when the size is unknown or nothing is running. */
    progress: (state): number | null => {
      if (!state.total || state.total <= 0) return null;
      return Math.min(100, Math.round((state.downloaded / state.total) * 100));
    },
    /** True when this build can replace itself rather than only linking to a download. */
    canInstall: (state) => state.available?.mode === "install",
  },

  actions: {
    /**
     * Asks the updater (or, failing that, GitHub) for the newest release. Throttled to
     * once a day; `force` is for a manual "check now" and for tests. Every failure is
     * silent by design: a desktop app that cannot reach the network must not nag or block.
     */
    async check(force = false): Promise<void> {
      if (this.checking) return;
      const stored = readState();
      if (!force && stored.lastCheck && Date.now() - stored.lastCheck < CHECK_INTERVAL_MS) return;

      this.checking = true;
      this.lastError = null;
      try {
        // Prefer the signed updater: it is the only path that can install, and it
        // knows the platform's real artifact. A dev build or a package-managed
        // install falls back to the GitHub release below.
        if ((await updateSupport()) === "install") {
          const fromUpdater = await this.checkWithUpdater();
          if (fromUpdater !== undefined) {
            this.applyResult(fromUpdater, stored);
            return;
          }
        }
        const release = await this.fetchLatestRelease();
        if (!release) {
          this.available = null;
          return;
        }
        this.applyResult(release, stored);
      } catch (error) {
        this.lastError = error instanceof Error ? error.message : String(error);
      } finally {
        writeState({ ...stored, lastCheck: Date.now() });
        this.checkedAt = Date.now();
        this.checking = false;
      }
    },

    /**
     * `undefined` means "the plugin could not answer" (no endpoint yet, no signature,
     * dev build) and the caller should try GitHub; `null` means "answered: up to date".
     */
    async checkWithUpdater(): Promise<AvailableUpdate | null | undefined> {
      try {
        const { check } = await import("@tauri-apps/plugin-updater");
        const update = await check();
        if (!update) {
          pendingUpdate = null;
          return null;
        }
        pendingUpdate = update as unknown as PendingUpdate;
        return {
          version: update.version,
          url: RELEASES_PAGE,
          mode: "install",
          notes: update.body ?? undefined,
        };
      } catch {
        pendingUpdate = null;
        return undefined;
      }
    },

    async fetchLatestRelease(): Promise<AvailableUpdate | null> {
      const response = await fetch(LATEST_RELEASE_API, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!response.ok) throw new Error(`GitHub API returned ${response.status}`);
      const release = (await response.json()) as {
        tag_name?: string;
        html_url?: string;
        body?: string;
        draft?: boolean;
        prerelease?: boolean;
      };
      const tag = (release.tag_name ?? "").trim();
      if (!tag || release.draft || release.prerelease) return null;
      if (!isNewer(tag, this.currentVersion)) return null;
      return {
        version: tag.replace(/^v/i, ""),
        url: release.html_url || RELEASES_PAGE,
        mode: "download",
        notes: release.body ?? undefined,
      };
    },

    applyResult(result: AvailableUpdate | null, stored = readState()): void {
      if (!result) {
        this.available = null;
        return;
      }
      if (stored.dismissed === result.version) return;
      this.available = result;
    },

    /**
     * Downloads and installs the pending update. In download mode it opens the
     * release page instead. Returns true when the app now needs a restart.
     */
    async install(): Promise<boolean> {
      if (!this.available) return false;
      if (this.available.mode === "download" || !pendingUpdate) {
        try {
          await openExternal(this.available.url);
        } catch {
          // No browser handler (server mode, locked-down desktop): the URL is in the tooltip.
        }
        return false;
      }

      this.phase = "downloading";
      this.downloaded = 0;
      this.total = null;
      this.lastError = null;
      try {
        await pendingUpdate.downloadAndInstall((event) => {
          if (event.event === "Started") {
            this.total = event.data.contentLength ?? null;
          } else if (event.event === "Progress") {
            this.downloaded += event.data.chunkLength ?? 0;
          } else if (event.event === "Finished") {
            this.phase = "installing";
          }
        });
        // On Windows the installer quits the app here; Linux and macOS come
        // back and ask for a restart.
        this.phase = "ready";
        return true;
      } catch (error) {
        this.phase = "idle";
        this.lastError = error instanceof Error ? error.message : String(error);
        return false;
      }
    },

    async restart(): Promise<void> {
      try {
        const { relaunch } = await import("@tauri-apps/plugin-process");
        await relaunch();
      } catch (error) {
        this.lastError = error instanceof Error ? error.message : String(error);
      }
    },

    /** Hides the banner for this version; the next release shows it again. */
    dismiss(): void {
      const stored = readState();
      writeState({ ...stored, dismissed: this.available?.version ?? stored.dismissed });
      this.available = null;
    },
  },
});
