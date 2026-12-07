import rawChangelog from "../../CHANGELOG.md?raw";

export interface ReleaseNote {
  version: string;
  date?: string;
  items: string[];
}

function cleanInline(text: string): string {
  return text
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/\*\*([^*]+)\*\*/g, "$1")
    .trim();
}

/**
 * Parses the Keep-a-Changelog file that ships inside the bundle. The homepage
 * must work offline, so it never fetches release notes just to draw the list.
 */
export function parseChangelog(source: string): ReleaseNote[] {
  const releases: ReleaseNote[] = [];
  let current: ReleaseNote | null = null;

  for (const line of source.split(/\r?\n/)) {
    const heading = /^##\s+\[([^\]]+)\](?:\s*-\s*(.+))?\s*$/.exec(line);
    if (heading) {
      const version = heading[1].trim();
      if (version.toLowerCase() === "unreleased") {
        current = null;
        continue;
      }
      current = { version, date: heading[2]?.trim(), items: [] };
      releases.push(current);
      continue;
    }
    if (!current) continue;
    const bullet = /^\s*[-*]\s+(.+)$/.exec(line);
    if (!bullet) continue;
    const item = cleanInline(bullet[1]);
    if (item && !current.items.includes(item)) current.items.push(item);
  }

  return releases.filter((release) => release.items.length > 0);
}

export const RELEASES: ReleaseNote[] = parseChangelog(rawChangelog);

export function recentReleases(count = 5): ReleaseNote[] {
  return RELEASES.slice(0, count);
}
