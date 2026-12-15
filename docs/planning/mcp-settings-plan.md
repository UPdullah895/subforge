# MCP in the app (branch `feat/mcp-settings` off `fix/editor-timeline-teleport`)

Status: plan for an AI implementer, reviewed by the orchestrating agent. **No release, no tag, no
merge to `main`, no push until the owner says «نزل».**

Goal: a dedicated **MCP** section in Settings that turns the existing `subforge-mcp` server on and
off, chooses stdio or HTTP and a port, shows status and the endpoint, lists the tools with their
descriptions, and gives a copyable client config. The MCP server itself is not changed, and the tool
set stays at the ten tools it has today.

---

## 0. Ground rules

| Rule | Detail |
|---|---|
| Repository | `/home/updullah/Documents/Projects/subforge`. Never work in `/home/updullah/Projects/subforge` (a stale checkout). |
| Branch | `feat/mcp-settings`, created from `fix/editor-timeline-teleport` (commit `103bc21`). Never commit on `main`, `feat/editor` or `feat/ia-restructure`. |
| Never push | No push, no PR, no merge, no tag, no version bump, no release. |
| **Never touch these two files** | `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock`. They carry the owner's uncommitted xdg-portal work. **No new crate dependency may be added** — if the work seems to need one, stop and report instead. |
| No packaging changes | `src-tauri/tauri.conf.json`, `tauri.windows.conf.json`, `tauri.linux.conf.json`, `src-tauri/build.rs`, `packaging/`, `scripts/` stay as they are. Bundling the MCP binary into installers is out of scope. |
| Do not change the MCP crate | `crates/subforge-mcp/**` is read-only for this work. |
| No Teleport | Never use `<Teleport>` with a target rendered by the same component. Use `v-if`. |
| Existing tests | Never change or delete an existing assertion. New test files are fine. |
| No drive-by fixes | Leave unrelated code alone and list what you noticed. |
| i18n parity | Every new key goes into **both** `src/i18n/en.json` and `src/i18n/ar.json`, with the Arabic strings given below. |
| RTL | Logical utilities only (`ms-`, `me-`, `ps-`, `pe-`, `start-`, `end-`, `border-s`, `border-e`). |
| Security | The HTTP transport binds **127.0.0.1 only**. Refuse any other host. Never log or echo API keys. |

### Verification after every commit

```bash
npx vue-tsc --noEmit   # clean
npm run lint           # clean
npm test               # 194 existing tests pass; new tests may be added
npm run build          # succeeds
cd src-tauri && cargo test --lib --locked --offline   # clean; see the Cargo rule below
```

**Cargo rule.** You are working in your own git worktree, so `src-tauri/Cargo.toml` and
`src-tauri/Cargo.lock` there are the committed versions, not the owner's edits. Always pass
`--locked` so the lock file cannot be rewritten, and after any cargo command confirm with
`git status --short src-tauri/Cargo.toml src-tauri/Cargo.lock` that neither file changed.

---

## 1. What exists today

`crates/subforge-mcp` is a standalone binary. It is **not** built, bundled, shipped, launched or
referenced by the desktop app; the README documents building it by hand. It speaks stdio by default
and streamable HTTP with `--http [ADDR]` (default `127.0.0.1:8091`, path `/mcp`, plus `/health`).
It has no authentication. `--version` prints `subforge-mcp <version>`; `--list-tools` prints the
tool specs as pretty JSON. It resolves its tools from `SUBFORGE_BUNDLED_DIR`, then `<exe dir>/bin`,
then `PATH`; it never reads the app's `AppConfig` tool paths.

The ten tools are `list_tracks`, `find_missing_languages`, `extract_subtitles`, `merge_subtitles`,
`convert_subtitle`, `shift_subtitle`, `plan_policy`, `library_audit`, `lint_subtitle`, `probe_media`.

The desktop app never binds a port and has no HTTP server; `src-tauri` has no `axum` and its `tokio`
has no `net` feature. There is no `tauri-plugin-shell`, so a child process can only be started from
Rust. Every existing spawn is short-lived and explicitly killed.

`AppConfig` (`src-tauri/src/config.rs`) has snake_case fields; every field added after v0 carries
`#[serde(default)]`, and a read failure falls back to defaults. The frontend mirrors it in
`src/stores/appStore.ts`, and `apiInvoke` does not validate on the Tauri path.

---

## 2. Files

| File | Change |
|---|---|
| `src-tauri/src/mcp.rs` | **new** — discovery, status, start/stop, tool listing, supervised child |
| `src-tauri/src/config.rs` | four new fields with defaults |
| `src-tauri/src/lib.rs` | register the module and commands, auto-start, stop on exit |
| `src/views/SettingsView.vue` | new `mcp` rail entry and section |
| `src/views/SettingsMcp.test.ts` | **new** |
| `src/stores/appStore.ts` | mirror the four config fields in the `AppConfig` interface |
| `src/i18n/en.json`, `src/i18n/ar.json` | new `settings.mcp.*` keys |

Nothing else may change.

---

## 3. Phase M1 — Rust side

Commit: `feat(mcp): expose the MCP server from the app`

1. **Config** (`src-tauri/src/config.rs`), all with `#[serde(default)]`:
   - `mcp_enabled: bool` → default `false`. Never bind a port without the owner's consent.
   - `mcp_transport: String` → default `"http"`. Accept `"http"` and `"stdio"` only.
   - `mcp_port: u16` → default `8091`.
   - `mcp_binary_path: Option<String>` → default `None`.
   Add them to `impl Default` too. Do not add a secret slot — none of these is a secret.
2. **Discovery** (`src-tauri/src/mcp.rs`), a pure function returning `(Option<PathBuf>, source)` in
   this order: the configured `mcp_binary_path`; `tools::bundled_dir()`; the app executable's
   directory joined with `bin`; then `PATH`. `source` is `"custom" | "bundled" | "beside_exe" |
   "path" | "not_found"`.
3. **Supervised child.** A managed struct holding the `tokio::process::Child` for HTTP mode, with
   `kill_on_drop(true)` and the existing hide-window helper so Windows shows no console. Start it
   with `--http 127.0.0.1:<port>` only — refuse any host other than loopback. Stop it by killing the
   child and awaiting it. Starting when already running is a no-op that returns the current status.
   The app must stop the child on exit as well as on an explicit stop.
4. **Commands** (all `#[tauri::command]`, returning plain serialisable structs):
   - `mcp_status()` → `{ state: "stopped" | "running" | "error" | "not_found", source, binary, version, transport, endpoint, port, error }`. Running means the child is alive **and** a TCP connect to `127.0.0.1:<port>` succeeds; do not add an HTTP client dependency for this.
   - `mcp_start()` → uses the configured transport and port; stdio returns an explanatory error because the client launches that transport itself.
   - `mcp_stop()`.
   - `mcp_tools()` → runs the binary with `--list-tools` and returns `{ name, description }[]`; on failure returns an error string, never a panic.
5. **Auto-start.** In `lib.rs` setup, if `mcp_enabled` and the transport is `http`, start the child; a failure must be logged, never fatal.
6. **Tests** in `src-tauri/src/mcp.rs`: discovery order with a temporary fake executable, transport validation, loopback-only enforcement, and config defaults. Do not spawn the real server in a test.

---

## 4. Phase M2 — Settings section

Commit: `feat(settings): add the MCP section`

1. **Rail.** Extend `SettingsSection` with `"mcp"` and add
   `{ id: "mcp", labelKey: "settings.sections.mcp" }` to `sectionItems`, after `tools`. Wrap the new
   content in `<section v-show="section === 'mcp'" class="space-y-8">`, matching the other sections:
   an `<h2>` heading, a description line, and cards using `p-4 rounded-lg bg-bg-secondary
   border-border space-y-3`.
2. **Controls**, all state in `SettingsView`:
   - **Server** card: enable toggle (writes `config.mcp_enabled`), transport select (HTTP / stdio),
     port input (1–65535, HTTP only), binary path field with a "Locate…" button and a status badge
     showing the discovery source, and Start / Stop buttons for HTTP.
   - **Status** card: state, version, endpoint (`http://127.0.0.1:<port>/mcp`), and the last error.
     In stdio mode it explains that the MCP client launches the binary itself and shows the exact
     command and environment to use.
   - **Tools** card: the ten tools with name and description from `mcp_tools()`, loaded when the
     section is first shown.
   - **Client config** card: a read-only JSON block and a Copy button. HTTP:
     `{ "mcpServers": { "subforge": { "type": "http", "url": "http://127.0.0.1:8091/mcp" } } }`.
     stdio:
     `{ "mcpServers": { "subforge": { "command": "<binary>", "env": { "SUBFORGE_BUNDLED_DIR": "<bundled dir>" } } } }`.
     Copy uses `navigator.clipboard.writeText` inside a try/catch and falls back to selecting the
     text so the user can copy manually.
   - **Security note**, always visible in HTTP mode: the endpoint has no authentication and the tools
     can write files, so only run it on a machine you trust.
3. **Config writes** go through the existing `appStore.saveConfig()` path; nothing new is persisted
   anywhere else.
4. **i18n** — EN / AR:

   | Key | EN | AR |
   |---|---|---|
   | `settings.sections.mcp` | MCP | MCP |
   | `settings.mcp.title` | MCP server | خادم MCP |
   | `settings.mcp.desc` | Let an AI agent inspect and edit subtitles through the Model Context Protocol. | يتيح لوكيل ذكاء اصطناعي فحص الترجمات وتعديلها عبر بروتوكول Model Context Protocol. |
   | `settings.mcp.enable` | Run the MCP server | تشغيل خادم MCP |
   | `settings.mcp.transport` | Transport | وسيلة النقل |
   | `settings.mcp.transportHttp` | HTTP (in the app) | HTTP (داخل التطبيق) |
   | `settings.mcp.transportStdio` | stdio (launched by the client) | stdio (يشغّله العميل) |
   | `settings.mcp.port` | Port | المنفذ |
   | `settings.mcp.binary` | Server binary | ملف الخادم |
   | `settings.mcp.locate` | Locate… | تحديد… |
   | `settings.mcp.start` | Start | تشغيل |
   | `settings.mcp.stop` | Stop | إيقاف |
   | `settings.mcp.status` | Status | الحالة |
   | `settings.mcp.running` | Running | يعمل |
   | `settings.mcp.stopped` | Stopped | متوقّف |
   | `settings.mcp.notFound` | The MCP server binary was not found. Build it or point to it above. | لم يُعثر على ملف خادم MCP. ابنِه أو حدّده أعلاه. |
   | `settings.mcp.error` | Error | خطأ |
   | `settings.mcp.endpoint` | Endpoint | نقطة النهاية |
   | `settings.mcp.tools` | Tools | الأدوات |
   | `settings.mcp.toolsError` | Could not read the tool list. | تعذّرت قراءة قائمة الأدوات. |
   | `settings.mcp.clientConfig` | Client configuration | إعداد العميل |
   | `settings.mcp.copy` | Copy | نسخ |
   | `settings.mcp.copied` | Copied | تم النسخ |
   | `settings.mcp.stdioHint` | In stdio mode your MCP client starts the server itself. Use the configuration below. | في وضع stdio يشغّل عميل MCP الخادم بنفسه. استخدم الإعداد أدناه. |
   | `settings.mcp.securityNote` | The HTTP endpoint has no authentication and its tools can write files. Run it only on a machine you trust. | نقطة نهاية HTTP بلا مصادقة وأدواتها تستطيع الكتابة في الملفات. شغّلها على جهاز تثق به فقط. |

5. **Test** `src/views/SettingsMcp.test.ts`, in the style of `SettingsSources.test.ts`: mount
   `SettingsView` with `../api/client` and `../utils/dialog` mocked, assert the rail has an MCP
   entry, that the section shows the tool names returned by a stubbed `mcp_tools`, that the client
   config contains the endpoint for the configured port, and that the security note is present.

---

## 5. Out of scope — do not implement

- Bundling or shipping `subforge-mcp` with the installers.
- Adding tools to the MCP server, or changing `crates/subforge-mcp`.
- Authentication or tokens on the HTTP transport.
- Making the MCP server honour the app's custom tool paths (it only reads `SUBFORGE_BUNDLED_DIR`).
- An in-app MCP client or tool runner.

---

## 6. Report back

1. `git log --oneline fix/editor-timeline-teleport..HEAD` and `git diff --stat`.
2. The tail of each verification command, including `cargo test --lib --locked --offline`.
3. Confirmation that `src-tauri/Cargo.toml` and `src-tauri/Cargo.lock` are unmodified
   (`git status --short` on those two paths shows nothing).
4. Anything skipped and why; anything noticed but deliberately not changed.
5. The exact discovery order you implemented and what the Settings section shows when the binary is
   missing.
