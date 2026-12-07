import { describe, it, expect } from "vitest";
import { parseChangelog, RELEASES, recentReleases } from "./changelog";

describe("changelog parser", () => {
  it("parses versions, dates and bullets and skips Unreleased", () => {
    const source = `# Changelog

## [Unreleased]
- Not shipped yet

## [0.4.4] - 2026-12-07
### Fixed
- Windows: the prompt now goes over **stdin**.
- See [the issue](https://example.com) for details.

## [0.4.3] - 2026-12-06
### Added
- \`gemini\` engine
`;
    const releases = parseChangelog(source);
    expect(releases.map((release) => release.version)).toEqual(["0.4.4", "0.4.3"]);
    expect(releases[0].date).toBe("2026-12-07");
    expect(releases[0].items[0]).toContain("stdin");
    expect(releases[0].items[1]).toBe("See the issue for details.");
    expect(releases[1].items[0]).toBe("gemini engine");
  });

  it("returns nothing for an empty or malformed file", () => {
    expect(parseChangelog("")).toEqual([]);
    expect(parseChangelog("# Changelog\n\nNo releases here")).toEqual([]);
  });

  it("reads the real bundled changelog", () => {
    expect(RELEASES.length).toBeGreaterThan(0);
    expect(recentReleases(1).length).toBe(1);
    expect(RELEASES.some((release) => release.version.startsWith("0.4."))).toBe(true);
  });
});
