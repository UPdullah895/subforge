import { defineStore } from "pinia";
import { ref } from "vue";
import { apiInvoke } from "../api/client";
import { useBatchStore } from "./batchStore";
import { i18n } from "../i18n";

export type RenameProvider = "tmdb" | "tvmaze";
export type RenameMode = "manual" | RenameProvider;

export interface SeriesMatch {
  id: string;
  name: string;
  year?: number;
  poster_url?: string;
  provider: RenameProvider;
}

export interface Episode {
  season: number;
  episode: number;
  title: string;
}

export interface SeasonRule {
  season: number;
  from: number;
  to: number;
  /** Episode number written for the first matched source episode. */
  start: number;
}

export interface RenamePreviewRow {
  old_path: string;
  new_name?: string;
  matched: boolean;
  season?: number;
  episode?: number;
}

export interface ParsedFilename {
  series_guess: string;
  season?: number;
  episode?: number;
  tags: string[];
}

function fileExt(path: string): string {
  const name = path.split(/[/\\]/).pop() || path;
  const idx = name.lastIndexOf(".");
  return idx > 0 ? name.slice(idx + 1) : "";
}

// Same reserved-character replacement as `renamer::sanitize_filename` in the
// shared Rust crate (auto mode already goes through that one); typed
// manual names must not be able to contain path separators.
function sanitizeName(name: string): string {
  return name.replace(/[\\/:*?"<>|]/g, "_").trim();
}

function stemOf(path: string): string {
  const name = path.split(/[/\\]/).pop() || path;
  const idx = name.lastIndexOf(".");
  return idx > 0 ? name.slice(0, idx) : name;
}

function fileDir(path: string): string {
  const lastSlash = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return path.substring(0, lastSlash + 1);
}

export const useRenameStore = defineStore("rename", () => {
  const mode = ref<RenameMode>("manual");
  const query = ref("");
  const results = ref<SeriesMatch[]>([]);
  const selectedSeries = ref<SeriesMatch | null>(null);
  const episodes = ref<Episode[]>([]);
  const pattern = ref("{title} - S{s}E{e} - {episodeTitle}");
  const previewRows = ref<RenamePreviewRow[]>([]);
  const manualNames = ref<Record<string, string>>({});
  const manualPattern = ref("{name} - S{s}E{e}");
  const manualPatternName = ref("");
  // Pattern used to read the existing episode number (e.g. S{s}E{e},
  // {s}x{e}, E{e}, "- {e} -", "[{e}]"), or "auto" to try each preset.
  const manualInputPattern = ref("auto");
  const manualSeasonRules = ref<SeasonRule[]>([{ season: 1, from: 1, to: 12, start: 1 }]);
  // Fallback for files with no episode number in their name.
  const manualFallbackStart = ref(1);
  const loading = ref(false);
  // Also rename `Video.eng.srt`-style subtitle files sitting next to a video,
  // so they stay matched to it (Plex/Jellyfin pair them by file name).
  const renameSidecars = ref(true);
  const error = ref<string | null>(null);

  function reset() {
    mode.value = "manual";
    query.value = "";
    results.value = [];
    selectedSeries.value = null;
    episodes.value = [];
    previewRows.value = [];
    manualNames.value = {};
    manualPatternName.value = "";
    manualInputPattern.value = "auto";
    manualSeasonRules.value = [{ season: 1, from: 1, to: 12, start: 1 }];
    manualFallbackStart.value = 1;
    error.value = null;
  }

  function fileNameOnly(path: string): string {
    return path.split(/[/\\]/).pop() || path;
  }

  const MANUAL_INPUT_PRESETS = ["S{s}E{e}", "{s}x{e}", "E{e}", "- {e} -", "[{e}]"] as const;

  function escapeRegex(value: string): string {
    return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  }

  /** Reads a season/episode (or episode-only) number from one file name. */
  function parseEpisodeFromName(name: string, pattern: string): { season?: number; episode: number } | null {
    if (pattern === "auto") {
      for (const preset of MANUAL_INPUT_PRESETS) {
        const parsed = parseEpisodeFromName(name, preset);
        if (parsed) return parsed;
      }
      return null;
    }
    const stem = name.replace(/\.[^.]+$/, "");
    if (pattern === "- {e} -") {
      // Accept both `Show - 01 -` and `Show - 01` (no trailing dash).
      const dashMatch = /-\s*(\d{1,4})(?=\s*(?:-|$))/.exec(stem);
      return dashMatch ? { episode: Number(dashMatch[1]) } : null;
    }
    let regex = "";
    const groups: ("season" | "episode")[] = [];
    for (const part of pattern.split(/(\{[se]\})/)) {
      if (!part) continue;
      if (part === "{s}") {
        regex += "(\\d{1,3})";
        groups.push("season");
      } else if (part === "{e}") {
        regex += "(\\d{1,4})";
        groups.push("episode");
      } else {
        regex += escapeRegex(part).replace(/\s+/g, "\\s*");
      }
    }
    if (!regex) return null;
    const match = new RegExp(regex, "i").exec(stem);
    if (!match) return null;
    let season: number | undefined;
    let episode: number | undefined;
    groups.forEach((kind, index) => {
      const value = Number(match[index + 1]);
      if (kind === "season") season = value;
      else episode = value;
    });
    return episode == null ? null : { season, episode };
  }

  /**
   * Suggests the source episode pattern and season ranges from the selected
   * files. The user can edit every value afterwards; this is only a starting
   * point for packs that carry absolute episode numbers or no season tag.
   */
  function suggestManualSetup(files: string[]) {
    const names = files.slice(0, 8).map(fileNameOnly);
    let best = "auto";
    let bestScore = 0;
    for (const preset of MANUAL_INPUT_PRESETS) {
      const score = names.filter((name) => parseEpisodeFromName(name, preset)).length;
      if (score > bestScore) {
        best = preset;
        bestScore = score;
      }
    }
    manualInputPattern.value = bestScore > 0 ? best : "auto";
    const parsed = files
      .map((path) => parseEpisodeFromName(fileNameOnly(path), manualInputPattern.value))
      .filter((entry): entry is { season?: number; episode: number } => entry !== null);
    const seasons = Array.from(new Set(parsed.map((entry) => entry.season).filter((s): s is number => s != null))).sort((a, b) => a - b);
    if (seasons.length > 0) {
      manualSeasonRules.value = seasons.map((season) => {
        const episodes = parsed
          .filter((entry) => entry.season === season)
          .map((entry) => entry.episode);
        return {
          season,
          from: Math.min(...episodes),
          to: Math.max(...episodes),
          start: 1,
        };
      });
    } else {
      manualSeasonRules.value = [
        { season: 1, from: 1, to: Math.max(1, files.length), start: 1 },
      ];
    }
  }

  function addSeasonRule() {
    const last = manualSeasonRules.value[manualSeasonRules.value.length - 1];
    const nextSeason = last ? last.season + 1 : 1;
    const from = last ? last.to + 1 : 1;
    manualSeasonRules.value.push({ season: nextSeason, from, to: from, start: 1 });
  }

  function removeSeasonRule(index: number) {
    if (manualSeasonRules.value.length <= 1) return;
    manualSeasonRules.value.splice(index, 1);
  }

  /**
   * Fills manualNames using the source episode pattern, the season ranges and
   * the output naming pattern. Rows stay individually editable afterwards.
   */
  async function applyManualPattern(files: string[]) {
    const rules = manualSeasonRules.value
      .filter((rule) => Number.isFinite(rule.season) && Number.isFinite(rule.from) && Number.isFinite(rule.to))
      .map((rule) => ({
        season: Math.max(1, Math.round(rule.season)),
        from: Math.max(1, Math.round(Math.min(rule.from, rule.to))),
        to: Math.max(1, Math.round(Math.max(rule.from, rule.to))),
        start: Math.max(1, Math.round(rule.start || 1)),
      }))
      .sort((a, b) => a.season - b.season);
    if (rules.length === 0) {
      error.value = i18n.global.t("rename.rulesRequired");
      return;
    }
    if (manualPattern.value.includes("{name}") && !manualPatternName.value.trim()) {
      error.value = i18n.global.t("rename.nameRequired");
      return;
    }
    error.value = null;
    const fallbackStart = Number.isFinite(manualFallbackStart.value)
      ? Math.max(1, Math.round(manualFallbackStart.value))
      : 1;
    files.forEach((path, index) => {
      const parsed = parseEpisodeFromName(fileNameOnly(path), manualInputPattern.value);
      const sourceEpisode = parsed?.episode ?? fallbackStart + index;
      let rule = parsed?.season != null
        ? rules.find((entry) => entry.season === parsed.season && sourceEpisode >= entry.from && sourceEpisode <= entry.to)
        : undefined;
      if (!rule) rule = rules.find((entry) => sourceEpisode >= entry.from && sourceEpisode <= entry.to);
      if (!rule) {
        manualNames.value[path] = "";
        return;
      }
      const episode = Math.max(1, rule.start + (sourceEpisode - rule.from));
      manualNames.value[path] = manualPattern.value
        .replace(/\{name\}/g, manualPatternName.value)
        .replace(/\{s\}/g, String(rule.season).padStart(2, "0"))
        .replace(/\{e\}/g, String(episode).padStart(2, "0"));
    });
  }

  async function guessQueryFrom(firstFile: string) {
    try {
      const name = firstFile.split(/[/\\]/).pop() || firstFile;
      const parsed = await apiInvoke<ParsedFilename>("parse_filename", { name });
      query.value = parsed.series_guess;
    } catch {
      // Non-fatal — leave the search box empty for the user to fill in.
    }
  }

  async function search() {
    if (mode.value === "manual" || !query.value.trim()) return;
    loading.value = true;
    error.value = null;
    try {
      results.value = await apiInvoke<SeriesMatch[]>("search_series", {
        provider: mode.value,
        query: query.value,
      });
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
      results.value = [];
    } finally {
      loading.value = false;
    }
  }

  async function selectSeries(series: SeriesMatch) {
    selectedSeries.value = series;
    loading.value = true;
    error.value = null;
    try {
      episodes.value = await apiInvoke<Episode[]>("get_episodes", {
        provider: series.provider,
        series_id: series.id,
      });
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
      episodes.value = [];
    } finally {
      loading.value = false;
    }
  }

  async function buildPreview(files: string[]) {
    error.value = null;
    if (mode.value === "manual") {
      previewRows.value = files.map((f) => {
        const base = sanitizeName(manualNames.value[f] ?? "");
        const ext = fileExt(f);
        return {
          old_path: f,
          new_name: base ? `${base}${ext ? "." + ext : ""}` : undefined,
          matched: true,
        };
      });
      return;
    }
    if (!selectedSeries.value) return;
    loading.value = true;
    try {
      previewRows.value = await apiInvoke<RenamePreviewRow[]>("preview_rename", {
        files,
        episodes: episodes.value,
        series_title: selectedSeries.value.name,
        pattern: pattern.value,
      });
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e);
    } finally {
      loading.value = false;
    }
  }

  function setRowOverride(oldPath: string, ep: Episode) {
    const row = previewRows.value.find((r) => r.old_path === oldPath);
    if (!row) return;
    row.season = ep.season;
    row.episode = ep.episode;
    row.matched = true;
    const ext = fileExt(oldPath);
    const title = selectedSeries.value?.name ?? "";
    const name = pattern.value
      .replace("{title}", title)
      .replace("{s}", String(ep.season).padStart(2, "0"))
      .replace("{e}", String(ep.episode).padStart(2, "0"))
      .replace("{episodeTitle}", ep.title)
      .replace("{quality}", "");
    row.new_name = `${name}${ext ? "." + ext : ""}`;
  }

  // External subtitle files that follow a video's rename.
  function sidecarMapping(rows: RenamePreviewRow[]): { old_path: string; new_path: string }[] {
    if (!renameSidecars.value) return [];
    const files = useBatchStore().scannedFiles;
    const out: { old_path: string; new_path: string }[] = [];
    for (const row of rows) {
      if (!row.new_name) continue;
      const oldStemPath = `${fileDir(row.old_path)}${stemOf(row.old_path)}`;
      const newStemPath = `${fileDir(row.old_path)}${stemOf(row.new_name)}`;
      if (oldStemPath === newStemPath) continue;
      const file = files.find((f) => f.path === row.old_path);
      for (const sub of file?.external_subs ?? []) {
        if (sub.status === "error" || !sub.path.startsWith(`${oldStemPath}.`)) continue;
        out.push({ old_path: sub.path, new_path: newStemPath + sub.path.slice(oldStemPath.length) });
      }
    }
    return out;
  }

  function sidecarCount(): number {
    return sidecarMapping(previewRows.value).length;
  }

  async function apply(): Promise<number> {
    const rows = previewRows.value.filter((r) => r.new_name);
    const mapping = [
      ...rows.map((r) => ({
        old_path: r.old_path,
        new_path: `${fileDir(r.old_path)}${r.new_name}`,
      })),
      ...sidecarMapping(rows),
    ];
    if (mapping.length === 0) return 0;

    const renamed = await apiInvoke<number>("apply_rename", { mapping });

    if (mode.value !== "manual" && selectedSeries.value) {
      const { name, year, provider, id } = selectedSeries.value;
      for (const row of rows) {
        if (row.season == null || row.episode == null) continue;
        const newPath = `${fileDir(row.old_path)}${row.new_name}`;
        useBatchStore().setResolvedMetadata(newPath, {
          title: name,
          year,
          season: row.season,
          episode: row.episode,
          provider,
          seriesId: id,
        });
      }
    }

    return renamed;
  }

  return {
    mode,
    query,
    results,
    selectedSeries,
    episodes,
    pattern,
    previewRows,
    manualNames,
    manualPattern,
    manualPatternName,
    manualInputPattern,
    manualSeasonRules,
    manualFallbackStart,
    loading,
    error,
    renameSidecars,
    sidecarCount,
    reset,
    guessQueryFrom,
    search,
    selectSeries,
    buildPreview,
    setRowOverride,
    suggestManualSetup,
    addSeasonRule,
    removeSeasonRule,
    applyManualPattern,
    apply,
  };
});
