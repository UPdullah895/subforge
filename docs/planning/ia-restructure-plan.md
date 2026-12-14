# IA restructure — Home, Editor, Settings (branch `feat/ia-restructure` off `feat/editor`)

Status: plan for an AI implementer, reviewed by the orchestrating agent. **No release, no tag, no merge
to `main`, no push until the owner says «نزل».**

Scope: reorganize navigation, the Home entry points and the Settings section so the app reads as
**Home → Editor → Tools → Settings**. Restructure only: no behaviour change, no new capability, no
backend work.

---

## 0. Ground rules (read before touching anything)

| Rule | Detail |
|---|---|
| Repository | `/home/updullah/Documents/Projects/subforge` (Tauri 2 + Vue 3 + Pinia). Not `~/Projects/subforge`, which is a stale checkout. |
| Branch | Create `feat/ia-restructure` from `feat/editor` (HEAD `6d71636`). `feat/editor` keeps Home **and** Editor; `main` has neither. Never commit on `main` or `feat/editor`. |
| Never push | No `git push`, no PR, no tag, no version bump, no release. |
| Untouchable | `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/Cargo.toml.bak.2026-12-13-portal` are the owner's uncommitted portal work. Do not stage, commit, revert, or edit them. Do not run `cargo`, `tauri build`, or anything that rewrites `Cargo.lock`. |
| No backend | Nothing under `src-tauri/`, `crates/`, `server/`, `scripts/`. This plan needs no Rust change. |
| No dependencies | No `package.json` / `package-lock.json` change. No new npm package. |
| No config changes | `vite.config.ts`, `vitest.config.ts`, `tsconfig*.json`, `eslint.config.js`, `index.html` stay as they are. |
| No behaviour change | Same default view, same view ids, same stores' logic, same backend commands, same localStorage keys, same job/notification behaviour, same drag-and-drop behaviour. |
| No drive-by fixes | If you notice a bug, a typo or an ugly line, leave it and list it in your report. |
| No test edits | Existing `*.test.ts` files must pass **unmodified**. If a step cannot be done without editing one, stop and report instead. |
| i18n parity | Every new key goes into **both** `src/i18n/en.json` and `src/i18n/ar.json`. Arabic is a first-class locale here; use the Arabic strings given below. |
| RTL | Use logical utilities only (`ms-`, `me-`, `ps-`, `pe-`, `start-`, `end-`, `border-s`, `border-e`, `text-start`). Never `ml-`/`left-`/`border-r` in new markup. |
| Design tokens | Reuse existing classes and tokens (`bg-bg-secondary`, `bg-bg-tertiary`, `border-border`, `text-text-primary/secondary/muted`, `text-accent`, `bg-accent/10`, `editor-tool`, `editor-menu`, `editor-primary`, `editor-secondary`). No new colours, fonts, shadows or animation. |
| Accessibility | New interactive elements are real `<button>`s with visible focus, `aria-current` where a selection is shown, and `aria-expanded` on a disclosure. |

### Verification (run after every commit; every commit must be green)

```bash
cd /home/updullah/Documents/Projects/subforge
npx vue-tsc --noEmit     # must be clean
npm run lint             # must be clean
npm test                 # 181 existing tests must pass, unmodified
npm run build            # must succeed
git status --short       # only the three src-tauri entries may appear as uncommitted
```

Baseline before you start: `vue-tsc` clean, ESLint clean, **181 tests pass** in 28 files.

---

## 1. What exists today (facts, not opinions)

Sidebar (`src/components/AppSidebar.vue:32-40`) is a flat list of seven items — Home, Editor, Subtitles,
Audio, Batch, Speech to Text, Translate — with Settings pinned in the footer (`119-138`). Home and
Editor sit at the same visual weight as five older tool pages.

`HomeView.vue` never links to the Editor: its only navigation targets are `translate`, `transcribe`,
`batch` and `settings` (lines 87, 158, 166, 174, 258, 428). The Editor is reachable from the sidebar
only.

`SettingsView.vue` (845 lines) is one scroll: header → Appearance → Updates → Translation Defaults →
Dependencies → Tool Paths → API & Providers → Subtitle Sources. Two different "Tools" concerns
(dependencies and tool paths) are separated by the translation section, and Updates sits between
Appearance and Translation.

The Editor already covers extraction, mux, clean, sync check, translate, transcribe and glossary, but
**not** format conversion, file-based retime/stretch, audio extract/merge/remove, batch scanning,
renaming or online subtitle sources. Those live only in the older pages, so **none of the five tool
pages may be removed or hidden by default** — they are grouped, not demoted in capability.

---

## 2. Target information architecture

```
Sidebar                          Settings (left rail, one group at a time)
┌──────────────────────┐         ┌────────────────────────────────────────────┐
│ Home                 │         │ General        │ Appearance                │
│ Editor               │         │ Translation    │ Translation Defaults      │
│ ▾ Tools              │         │ Providers&keys │ API & Providers           │
│    Subtitles         │         │ Sources        │ Subtitle Sources          │
│    Audio             │         │ Tools & deps   │ Dependencies + Tool Paths │
│    Speech to Text    │         │ Updates        │ Updates                   │
│    Translate         │         └────────────────────────────────────────────┘
│    Batch             │
│ ──────────────────── │
│ collapse · Settings  │
└──────────────────────┘
```

Home gains one primary quick action, **Open the editor**, ahead of the existing three.

Nothing is deleted. Every view id (`home`, `editor`, `subtitle`, `audio`, `batch`, `transcribe`,
`translate`, `settings`) keeps working, so notification routes, `openInTranscribe`, the title bar and
the `job-completed` listener in `App.vue:87` need no change.

---

## 3. Phase 1 — Navigation shell

**Files allowed:** `src/components/AppSidebar.vue`, `src/components/TitleBar.vue`,
`src/stores/appStore.ts`, `src/i18n/en.json`, `src/i18n/ar.json`. `src/App.vue` only if a type import
forces it — it should not.

1. **Group the tool pages.** In `AppSidebar.vue`, split `navItems` into two computed lists:
   `primaryItems` = `home`, `editor`; `toolItems` = `subtitle`, `audio`, `transcribe`, `translate`,
   `batch` — **in that order**. Render the primary list, then a group header button labelled
   `t("nav.tools")` with a chevron (`ChevronDown` / `ChevronRight` from `lucide-vue-next`) and
   `aria-expanded`, then the tool list.
   - Item markup, classes, `title` behaviour, the `nav.soon` badge and the click handler stay exactly
     as they are today.
   - The header is hidden when `app.sidebarCollapsed` (replace it with a thin `border-t border-border`
     divider) so the collapsed rail keeps its current look.
   - Default state is **expanded**, so nothing is hidden on first run.
2. **Group state.** Add `toolsGroupOpen = ref(true)` and a `toggleToolsGroup()` action to
   `appStore.ts`. In-memory only: no localStorage, no config write. This is the only change allowed in
   that store — do not touch `view`, `navigate`, `openInTranscribe`, config or theme logic.
3. **One source of truth for view ids.** `AppSidebar.vue:22-27` duplicates the view union. Import
   `ViewName` from `../stores/appStore` and type the `navigate` emit and both item lists with it.
4. **Title bar map.** `TitleBar.vue:26-44` is a nested ternary. Replace it with a
   `Record<ViewName, string>` of i18n keys plus the existing `home` and `editor` special cases. The
   produced strings must be byte-identical to today for every view, including `SubForge` alone on
   Home and ` (fileName)` on the Editor.
5. **i18n.** Add `nav.tools`: EN `"Tools"`, AR `"الأدوات"`.

Commit: `feat(nav): group the tool pages under Tools and unify the view ids`

---

## 4. Phase 2 — Settings section rail

**Files allowed:** `src/views/SettingsView.vue`, `src/i18n/en.json`, `src/i18n/ar.json`.

Keep every ref, computed, watcher, handler and store call in `SettingsView.vue` exactly where it is.
This phase moves **markup into groups and adds a rail**; it does not move state into child components
and does not create new files.

1. **Sections.** Add
   `type SettingsSection = "general" | "translation" | "providers" | "sources" | "tools" | "updates"`
   and `const section = ref<SettingsSection>("general")` (in-memory, no persistence).
2. **Rail.** Between the save-error banner and the content, add a `<nav>` with six buttons in this
   order, each `aria-current="page"` when active, styled like the sidebar's active item
   (`bg-accent/10 text-accent` active, `text-text-secondary hover:bg-bg-hover` idle):
   | id | label key | EN | AR |
   |---|---|---|---|
   | `general` | `settings.sections.general` | General | عام |
   | `translation` | `settings.sections.translation` | Translation | الترجمة |
   | `providers` | `settings.sections.providers` | Providers & keys | المزوّدون والمفاتيح |
   | `sources` | `settings.sections.sources` | Sources | المصادر |
   | `tools` | `settings.sections.tools` | Tools & dependencies | الأدوات والاعتماديات |
   | `updates` | `settings.sections.updates` | Updates | التحديثات |
3. **Grouping.** Wrap the existing sections in `<section v-show="section === '<id>'">` — **`v-show`,
   never `v-if`**, so every field stays mounted. Assign:
   - `general` ← Appearance
   - `translation` ← Translation Defaults
   - `providers` ← API & Providers
   - `sources` ← Subtitle Sources
   - `tools` ← Dependencies **and** Tool Paths
   - `updates` ← Updates
   Reorder the DOM to match the rail order. Inside each group, keep the existing inner markup, classes
   and every `data-testid` untouched.
4. **Layout.** Body becomes a row: rail `shrink-0 w-full md:w-56 border-b md:border-b-0 md:border-e
   border-border` and content `min-w-0 flex-1 overflow-auto p-6`. Under `md` the rail becomes a
   horizontally scrollable row of buttons. It must stay usable at 900×700 in both languages.
5. **Header and banner stay.** Title, tooltip, `Reset`, `Save` and the `data-testid="save-error"`
   banner keep their current position, text and behaviour.
6. **Hard constraints from the existing tests** (`SettingsView.test.ts`, `SettingsSources.test.ts`):
   - English strings `"Reset"`, `"Save"`, `"Auto-detect"`, `"Test"`, `"Not configured"`, `"Bundled"`
     and `"Enter the OpenSubtitles API key and username"` must still render.
   - All `data-testid`s must still exist: `save-error`, `update-status`, `update-install`,
     `update-check`, `subsource-status`, `input-ffmpeg`, `badge-ffmpeg`, `input-tmdb-key`,
     `input-deepl-key`, `input-openai-key`, `input-opencode-key`, `input-gemini-key`,
     `input-google-key`, `select-opencode-model`, `select-gemini-model`, `input-subsource-key`,
     `input-opensubtitles-key`, `input-opensubtitles-username`, `input-opensubtitles-password`,
     `opensubtitles-save`.
   - Provider order inside the group stays `tmdb, tvmaze, deepl, openai, opencode, gemini, google,
     ollama`, so the first `"Test"` button in the DOM is still TMDB.
   - The `save_config` → `get_tool_status` call sequence for a tool-path change is unchanged.

Commit: `feat(settings): group settings behind a section rail`

---

## 5. Phase 3 — Home entry point

**Files allowed:** `src/views/HomeView.vue`, `src/i18n/en.json`, `src/i18n/ar.json`.

Add one quick action, **first** in the existing quick-action row: an `Open the editor` button that
calls `app.navigate("editor")`, styled as the primary action (`editor-primary`-equivalent accent
button) with the `Clapperboard` icon already used by the sidebar. Keep the three existing actions and
their order after it. Add `home.quickEditor`: EN `"Open the editor"`, AR `"افتح المحرر"`.

Change nothing else on Home: stats, tips, recent activity, updates, missing-tools banner and their
handlers stay as they are.

Commit: `feat(home): lead the quick actions with the editor`

---

## 6. Phase 4 — Editor internals (organization only)

**Files allowed:** `src/views/EditorView.vue`, new files under `src/components/editor/`, new
`*.test.ts` files for those components.

`EditorView.vue` is 1861 lines with the toolbar, three menus and two dialogs inline. Split it so the
page is navigable. **Every extracted piece must behave identically** — same props in, same events
out, same disabled conditions, same keyboard shortcuts, same `modal` / `openMenu` state machine, same
`localStorage` key `subforge.editor.ui`.

1. `src/components/editor/EditorToolbar.vue` — the toolbar block (`1064-1178`): the tool buttons, the
   Subtitles / Audio / View menus and the Merge button. State stays in `EditorView` and is passed
   down; the component emits the same actions.
2. `src/components/editor/CleanDialog.vue` — the inline Clean modal (`1628-1668`).
3. `src/components/editor/SyncDialog.vue` — the inline Sync modal (`1670-1697`).
4. Collapse the duplicated waveform block (`1424-1469` timeline-left vs `1493-1538` classic-right)
   into a single `WaveformTimeline` instance, keeping the existing visibility rules for each layout
   and the same props and events.
5. **Tests required.** Add one component test per new component, in the style of the existing
   `src/components/*.test.ts`: mount with the props `EditorView` passes, assert the emitted events and
   the disabled states. No new test may mock or change store logic.

If any extraction cannot be done without changing behaviour, **stop, revert that hunk, and report it**.
Do not improvise an alternative.

Commit: `refactor(editor): extract the toolbar and dialogs into components`

---

## 7. Out of scope — needs the owner's decision, do not implement

- Drag-and-drop onto the Editor (today only Subtitles, Audio, Batch and Speech to Text accept drops).
- Hiding or removing the five tool pages, or a "Legacy" label.
- Persisting the Settings section or the Tools group across restarts.
- Moving API keys out of Settings, or a provider-setup wizard.
- Any change to the Editor's menus, layout modes, panels or shortcuts.
- Editor features still open in `docs/planning/editor-page-plan.md` §15.

---

## 8. Report back

When finished, reply with:

1. The commit list (`git log --oneline feat/editor..HEAD`) and `git diff --stat feat/editor..HEAD`.
2. The tail of each verification command's output.
3. Anything you skipped, and why.
4. Anything you noticed but deliberately did **not** change.
5. Confirmation that `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock` and
   `src-tauri/Cargo.toml.bak.2026-12-13-portal` are still uncommitted and unmodified by you.
