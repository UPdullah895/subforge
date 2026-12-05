# In-app updates

SubForge uses Tauri's updater. The app asks
`https://github.com/UPdullah895/subforge/releases/latest/download/latest.json`
whether a newer version exists, downloads the platform's bundle, verifies its
Minisign signature against the public key compiled into the app, installs it and
offers a restart.

| Install | What "Update now" does |
| --- | --- |
| Windows `-setup.exe` (NSIS) | Downloads and runs the new setup silently (`installMode: passive`), then restarts |
| macOS `.dmg` (arm64) | Replaces the `.app` bundle, then restarts |
| Linux `.AppImage` | Replaces the AppImage file, then restarts |
| Linux `.deb` / `.rpm` / AUR | Opens the release page; the package manager owns those files |

`update_support` (in `src-tauri/src/commands/update.rs`) decides this at runtime:
on Linux it reports `install` only when the process is an AppImage (`APPIMAGE` is
set), and `download` otherwise. The frontend never guesses from the OS alone.

## Signing keys

The key pair lives outside the repository:

```
~/.config/subforge-keys/subforge-updater.key       # private, never commit
~/.config/subforge-keys/subforge-updater.key.pub   # public, already in tauri.conf.json
```

The public key is the `plugins.updater.pubkey` value in
`src-tauri/tauri.conf.json`. The private key must be a repository secret named
`TAURI_SIGNING_PRIVATE_KEY` (the workflow also passes an optional
`TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; the current key has no password). Add it
with:

```bash
gh secret set TAURI_SIGNING_PRIVATE_KEY -R UPdullah895/subforge \
  < ~/.config/subforge-keys/subforge-updater.key
```

or paste the file's contents at
`Settings → Secrets and variables → Actions → New repository secret`.

**Losing this key means every installed copy can never be updated again**,
because the app will keep checking signatures against the old public key. Back it
up somewhere that is not this machine's home directory. Rotating it is only safe
together with a new public key in a release that users install manually.

## Releasing

1. Merge the release branch into `main`, bump the version everywhere
   (`npm run check:versions` must agree), update `CHANGELOG.md`.
2. Tag and push: `git tag v0.4.0 && git push origin v0.4.0`.
3. The Release workflow builds every platform. `tauri-action` is told **not** to
   write `latest.json` (`includeUpdaterJson: false`), because each matrix leg
   would overwrite the previous one; the `updater-json` job runs afterwards and
   `scripts/release-latest-json.mjs` pairs each installer with its `.sig` and
   uploads one complete file.
4. Confirm the release has `latest.json` plus one `.sig` per installer:

   ```bash
   gh release view v0.4.0 --json assets -q '.assets[].name'
   ```

5. Update the AUR `PKGBUILD`s: `updpkgsums` against the published tag/`.deb`
   (they are committed with `SKIP` until then), then push them to the AUR.

## Testing an update locally

A `tauri dev` build does not know its endpoint and will fall back to the GitHub
REST check (link only). To exercise the real install path, build an AppImage with
the private key in the environment and run it:

```bash
export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.config/subforge-keys/subforge-updater.key)"
npm run tauri build -- --bundles appimage --config packaging/tauri.updater.conf.json
./src-tauri/target/release/bundle/appimage/*.AppImage
```

Updater artifacts are opt-in (`packaging/tauri.updater.conf.json`) so an ordinary
`tauri build` on a contributor's machine does not demand the signing key; the
release workflow passes that config for every platform.

The check is throttled to once a day; use **Settings → Updates → Check now** to
force it. Dismissing a version stores it in `localStorage` under
`subforge.update`.
