#!/usr/bin/env node
// Build ONE `latest.json` for the Tauri updater and upload it to the release.
//
// tauri-action writes a latest.json per matrix leg, and the last upload wins —
// which leaves every other platform ("windows-x86_64", "linux-x86_64", …)
// without an update. This runs once after all builds, reads the artifacts that
// are actually attached to the release, pairs each installer with its `.sig`,
// and rewrites the file with every platform that was built.
//
// Usage: node scripts/release-latest-json.mjs <tag>   (needs gh authenticated)
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";

const tag = process.argv[2] ?? process.env.TAG;
const repo = process.env.GITHUB_REPOSITORY ?? "UPdullah895/subforge";
if (!tag) {
  console.error("usage: release-latest-json.mjs <tag>");
  process.exit(1);
}

const gh = (args) =>
  execFileSync("gh", args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });

const release = JSON.parse(gh(["api", `repos/${repo}/releases/tags/${tag}`]));
const assets = release.assets ?? [];
const byName = new Map(assets.map((asset) => [asset.name, asset]));

// Platform key -> installer name pattern. Only these three targets are built,
// and macOS is Apple Silicon only (the release matrix has no Intel Mac).
const targets = [
  ["windows-x86_64", /-setup\.exe$/i],
  ["linux-x86_64", /\.AppImage$/i],
  ["darwin-aarch64", /\.app\.tar\.gz$/i],
];

const platforms = {};
for (const [key, pattern] of targets) {
  const installer = assets.find((asset) => pattern.test(asset.name));
  if (!installer) {
    console.warn(`no installer for ${key} in ${tag}; leaving it out`);
    continue;
  }
  const signatureAsset = byName.get(`${installer.name}.sig`);
  if (!signatureAsset) {
    console.error(`missing ${installer.name}.sig — was the build signed?`);
    process.exit(1);
  }
  const signature = gh([
    "api",
    `repos/${repo}/releases/assets/${signatureAsset.id}`,
    "-H",
    "Accept: application/octet-stream",
  ]).trim();
  platforms[key] = {
    signature,
    url: installer.browser_download_url,
  };
}

if (Object.keys(platforms).length === 0) {
  console.error(`no updater artifacts found in ${tag}`);
  process.exit(1);
}

const notes = (release.body ?? "").trim().slice(0, 4000);
const latest = {
  version: tag.replace(/^v/, ""),
  notes,
  pub_date: new Date().toISOString(),
  platforms,
};

writeFileSync("latest.json", `${JSON.stringify(latest, null, 2)}\n`);
gh(["release", "upload", tag, "latest.json", "--clobber"]);
console.log(`latest.json for ${latest.version}: ${Object.keys(platforms).join(", ")}`);
