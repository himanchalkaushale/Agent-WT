# agentwt UI redesign plan

Status: implemented (Phases 1-6); polish remains
Scope: local web UI (`agentwt serve`) and shared data/API changes
Out of scope for this plan: TUI visual redesign, embedded terminal, macOS release work

---

## 1. Goals

Make the web UI feel like a serious developer tool:

- Fast to scan: worktrees, agents, PRs, and health at a glance.
- Fast to act: create sessions, open agents, sync, merge, and clean up without leaving the page.
- Safe by default: destructive actions require confirmation; merges preview conflicts first.
- Built for parallel agents: prompt-first session creation, batch create, logs, and diffs.
- Polished: light/dark themes, GSAP transitions, keyboard-first navigation.

Non-goals:

- Automatic conflict resolution.
- Automatic push.
- Replacing Git or the CLI.
- Charts or cost analytics.

---

## 2. Locked design decisions

| Area | Decision |
|---|---|
| Theme | Light + dark, dark default |
| Accent | Amber `#f59e0b` |
| Style | Minimal developer tool + modern SaaS dashboard |
| Animations | GSAP |
| Density | Comfortable |
| Typography | Geist + Geist Mono |
| References | Linear + Vercel |
| Navigation | Collapsible left sidebar |
| Worktrees | Split list/detail |
| Details | Side panel on desktop, drawer on tablet |
| Responsive | Desktop + tablet |
| New session | Modal |
| Session fields | Name, agent, base, remote, no-launch, initial prompt |
| Batch create | In scope, after the core redesign |
| Actions | Primary inline + `...` menu + `Ctrl+K` palette |
| Merge target | Always ask |
| Merge preview | `git merge-tree --write-tree` |
| Merge safety | Refuse dirty target or running agent |
| Push | Separate action, never automatic |
| Terminal | External first, embedded later |
| Columns | Name, branch, status, clean/dirty, ahead/behind, PR |
| Details tabs | Overview, PR, Logs, Diff |
| Logs | Live tail + download |
| Diff | File list + unified diff |
| PR data | Number, title, state, URL, checks, review, mergeability, base/head, updated |
| Metrics | Last commit, runtime, ahead/behind |
| Keyboard | Full shortcuts + command palette |
| Notifications | Toasts + desktop notifications |
| Refresh | Adaptive: 2s running, 10s idle |
| Confirmations | Modal + details + typed confirmation for force actions |
| Styling | Tailwind CSS + shadcn/ui |
| Icons | Lucide |
| Charts | None |
| Data layer | TanStack Query |
| Branding | Typographic wordmark only; no image assets |
| Tagline | “Many agents. One repo. Zero collisions.” |
| Favicon | Transparent branch icon |

---

## 3. Current state

### Frontend

- `web/src/App.tsx` is a single large component.
- `web/src/styles.css` is plain CSS.
- `web/src/api.ts` is a small `fetch` wrapper.
- `web/src/types.ts` mirrors the Rust API.
- No router, no component library, no query cache, no animations.

### Backend

- `src/web/mod.rs` serves the API and embedded assets.
- `src/api/mod.rs` defines the typed DTOs.
- `src/worktree/mod.rs` implements `Service`.
- `src/pr/mod.rs` implements PR/MR lookup.
- `src/session/mod.rs` supervises agents.
- `src/tui/mod.rs` is the terminal dashboard.

### API today

```text
GET  /api/health
GET  /api/snapshot
GET  /api/config
GET  /api/pr
POST /api/actions/start
POST /api/actions/open
POST /api/actions/sync
POST /api/actions/stop
POST /api/actions/cleanup
POST /api/actions/forget
POST /api/actions/reconcile
POST /api/actions/gc
POST /api/actions/doctor
```

---

## 4. Target architecture

```text
web/src/
├── main.tsx
├── App.tsx
├── router.tsx
├── api/
│   ├── client.ts
│   ├── queries.ts
│   └── types.ts
├── components/
│   ├── layout/
│   │   ├── AppShell.tsx
│   │   ├── Sidebar.tsx
│   │   └── TopBar.tsx
│   ├── dashboard/
│   │   ├── SummaryCards.tsx
│   │   ├── WorktreeList.tsx
│   │   ├── WorktreeRow.tsx
│   │   └── WorktreeDetails.tsx
│   ├── sessions/
│   │   ├── NewSessionDialog.tsx
│   │   ├── BatchCreateDialog.tsx
│   │   └── PromptField.tsx
│   ├── details/
│   │   ├── OverviewTab.tsx
│   │   ├── PrTab.tsx
│   │   ├── LogsTab.tsx
│   │   └── DiffTab.tsx
│   ├── merge/
│   │   ├── MergeDialog.tsx
│   │   └── MergePreview.tsx
│   ├── common/
│   │   ├── CommandPalette.tsx
│   │   ├── ConfirmDialog.tsx
│   │   ├── EmptyState.tsx
│   │   ├── StatusBadge.tsx
│   │   ├── ThemeToggle.tsx
│   │   └── Wordmark.tsx
│   └── ui/                  # shadcn/ui primitives
├── hooks/
│   ├── useTheme.ts
│   ├── useKeyboardShortcuts.ts
│   └── useGsap.ts
├── lib/
│   ├── utils.ts
│   └── format.ts
└── styles/
    └── globals.css
```

### Routes

```text
/                     -> redirect to /worktrees
/worktrees            -> list
/worktrees/:name      -> list + details
/agents               -> agent adapters
/doctor               -> diagnostics
/config               -> configuration
```

Use `react-router-dom` for deep links and browser back/forward.

---

## 5. Dependencies

### Runtime

```text
react
react-dom
react-router-dom
@tanstack/react-query
gsap
lucide-react
sonner
cmdk
next-themes
class-variance-authority
clsx
tailwind-merge
@radix-ui/react-dialog
@radix-ui/react-dropdown-menu
@radix-ui/react-tabs
@radix-ui/react-tooltip
@radix-ui/react-select
@radix-ui/react-checkbox
@radix-ui/react-switch
@radix-ui/react-scroll-area
@radix-ui/react-separator
@radix-ui/react-slot
@fontsource-variable/geist
@fontsource-variable/geist-mono
```

### Dev

```text
tailwindcss
postcss
autoprefixer
vitest
@testing-library/react
@testing-library/jest-dom
jsdom
```

### Backend

```text
portable-pty   # PTY-based log capture and future embedded terminal
```

---

## 6. Design system

### Colors

Use CSS variables in `globals.css` and Tailwind theme tokens.

```css
:root {
  --background: 0 0% 100%;
  --foreground: 240 10% 3.9%;
  --card: 0 0% 100%;
  --card-foreground: 240 10% 3.9%;
  --primary: 38 92% 50%;          /* amber #f59e0b */
  --primary-foreground: 0 0% 100%;
  --secondary: 240 4.8% 95.9%;
  --muted: 240 4.8% 95.9%;
  --muted-foreground: 240 3.8% 46.1%;
  --border: 240 5.9% 90%;
  --ring: 38 92% 50%;
  --success: 142 71% 45%;
  --warning: 38 92% 50%;
  --danger: 0 84% 60%;
}

.dark {
  --background: 240 10% 3.9%;
  --foreground: 0 0% 98%;
  --card: 240 10% 5.9%;
  --card-foreground: 0 0% 98%;
  --primary: 38 92% 50%;
  --primary-foreground: 240 10% 3.9%;
  --secondary: 240 3.7% 15.9%;
  --muted: 240 3.7% 15.9%;
  --muted-foreground: 240 5% 64.9%;
  --border: 240 3.7% 15.9%;
  --ring: 38 92% 50%;
}
```

### Typography

- UI: Geist Variable.
- Mono: Geist Mono Variable for paths, IDs, branches, status.
- Fallback: `ui-sans-serif`, `ui-monospace`.

### Spacing and radius

- Base radius: `0.5rem`.
- Card radius: `0.75rem`.
- Comfortable density: 12px/16px padding, 40px row height.
- Sidebar width: 240px expanded, 64px collapsed.

### Motion

Use GSAP for:

- Sidebar collapse/expand.
- Route transitions (fade + 8px slide).
- Summary card entrance (stagger).
- Worktree row entrance (stagger, max 20 rows).
- Dialog open/close (scale + fade).
- Details panel tab switch (fade).
- Merge preview result (fade/slide).

Rules:

- Respect `prefers-reduced-motion`.
- Keep durations 120–240ms.
- Never animate layout-critical text.
- Use `gsap.context()` and clean up on unmount.

---

## 7. Backend changes

### 7.1 Logs

Goal: live tail + download per session.

Problem: the agent runs in an external terminal with inherited stdio, so its output is not captured.

Plan:

1. Add `portable-pty`.
2. Change `src/session/mod.rs` `run` to spawn the agent inside a PTY.
3. Tee PTY output to:
   - the current terminal (stdout),
   - a log file at `state/repos/<repo-id>/logs/<session-id>.log`.
4. Forward stdin to the PTY.
5. Preserve exit code and signal behavior.
6. Add `RepositoryStore::log_path(session_id)`.
7. Add `Service::read_log(name, lines) -> Result<Vec<String>>`.
8. Add `Service::log_path(name) -> Result<PathBuf>` for download.
9. API:
   - `GET /api/worktrees/:id/logs?lines=200` -> `{ lines: string[] }`
   - `GET /api/worktrees/:id/logs/download` -> `text/plain`
10. TUI: add a `Logs` view or a `l` key to show the last 200 lines.

Risk: PTY behavior differs across platforms. Test with Pi, Codex, Claude, and a plain shell.

Fallback if PTY capture is unstable:

- Capture only supervisor/action output.
- Show a clear “live agent logs require the embedded terminal” message.
- Keep the download endpoint for supervisor logs.

### 7.2 Diff

Goal: show what changed in a session.

Plan:

1. Add `Service::worktree_diff(name) -> Result<DiffResult>`.
2. Run in the session worktree:
   - `git diff --stat <base> --`
   - `git diff <base> --`
3. `DiffResult { stat: String, patch: String, base: String }`.
4. API: `GET /api/worktrees/:id/diff`.
5. Frontend renders:
   - file list from `--stat`,
   - unified diff with added/removed line colors,
   - empty state when there are no changes.

### 7.3 Merge preview and merge

Goal: safe, local-only merge with conflict preview.

Plan:

1. Add `Service::merge_preview(name, target) -> Result<MergePreview>`.
2. Resolve:
   - session branch from the session record,
   - target branch with `git rev-parse --verify <target>`.
3. Find the worktree where the target branch is checked out:
   - `git worktree list --porcelain`.
   - If the target is not checked out, return a clear error:
     “target branch `<target>` is not checked out; check it out in a worktree first.”
4. Refuse if:
   - the target worktree is dirty,
   - the session agent is still running,
   - the session worktree is missing.
5. Run:
   ```text
   git merge-tree --write-tree --name-only <target> <branch>
   ```
   - Exit code 0: clean.
   - Exit code 1: conflicts; parse the file names after the tree OID.
   - Other: return the Git error.
6. `MergePreview { clean, conflicts, target, branch, tree }`.
7. API:
   - `POST /api/actions/merge/preview` -> `{ session, target }`
   - `POST /api/actions/merge` -> `{ session, target }`
8. Merge action:
   - Re-run the safety checks.
   - Run `git merge --no-ff <branch>` in the target worktree.
   - Capture stdout/stderr.
   - On conflict, leave the merge in progress and report the conflicted files.
   - Never abort automatically.
9. Push action:
   - `POST /api/actions/push` -> `{ session, target, remote? }`
   - Run `git push <remote> <target>` in the target worktree.
   - Separate button, never automatic.

Git version check:

- `git merge-tree --write-tree` requires Git 2.38+.
- Detect with `git version` and return a clear error if unsupported.

### 7.4 Batch create

Goal: create many sessions from one form.

Plan:

1. API: `POST /api/actions/batch-start`
   ```json
   {
     "sessions": [
       { "name": "hero", "agent": "pi", "prompt": "..." },
       { "name": "about", "agent": "pi", "prompt": "..." }
     ]
   }
   ```
2. Backend runs `agentwt start` sequentially for each session.
3. Return:
   ```json
   {
     "results": [
       { "name": "hero", "ok": true, "stdout": "...", "stderr": "" },
       { "name": "about", "ok": false, "stdout": "", "stderr": "..." }
     ]
   }
   ```
4. Stop on the first failure or continue? Default: continue and report all results.
5. Frontend:
   - Textarea with one line per session: `name: prompt`.
   - Parse into a table preview.
   - Show per-session result after creation.

### 7.5 PR data

Extend `PrStatus` with:

```text
base_ref: Option<String>
head_ref: Option<String>
updated_at: Option<u64>
```

Update `gh` and `glab` parsing.

### 7.6 Metrics

Add to `WorktreeInfo`:

```text
last_commit_at: Option<u64>
```

Compute with:

```text
git show -s --format=%ct <head>
```

Runtime is computed in the frontend from `created_at` while the agent is running.

---

## 8. Frontend implementation

### 8.1 App shell

- `AppShell`:
  - collapsible sidebar,
  - top bar,
  - main content,
  - toast viewport,
  - command palette,
  - global dialogs.
- Sidebar:
  - wordmark,
  - Worktrees, Agents, Doctor, Config,
  - collapse toggle,
  - theme toggle,
  - version.
- Top bar:
  - repo name,
  - base branch,
  - refresh,
  - PR refresh,
  - new session button,
  - command palette trigger.

### 8.2 Summary cards

Cards:

- Running agents
- Dirty worktrees
- Open PRs
- Agents found

Each card:

- icon,
- value,
- label,
- subtle trend or hint,
- GSAP entrance stagger.

### 8.3 Worktree list

- Compact table with columns:
  - name,
  - branch,
  - status,
  - clean/dirty,
  - ahead/behind,
  - PR.
- Row click selects and updates the details panel.
- Row actions:
  - primary: Open, Agent,
  - `...` menu: Sync, Stop, Merge, Cleanup, Forget.
- Status badges:
  - running (green),
  - stale-runner (amber),
  - exited (muted),
  - external (muted),
  - dirty (red).
- Empty state:
  - wordmark,
  - tagline,
  - “Create your first session” button.

### 8.4 Details panel

Tabs:

1. **Overview**
   - path, branch, base, agent, status, clean, ahead/behind,
   - last commit, runtime,
   - quick actions.
2. **PR**
   - number, title, state, URL,
   - checks, review, mergeability,
   - base/head, updated.
3. **Logs**
   - live tail, last 200 lines,
   - auto-refresh while running,
   - download button.
4. **Diff**
   - file list,
   - unified diff,
   - empty state.

Responsive:

- Desktop: side panel.
- Tablet: drawer.

### 8.5 New session dialog

Fields:

- name (required),
- agent (select, default auto),
- base (optional),
- remote (optional),
- no-launch (switch),
- initial prompt (textarea).

Behavior:

- Validate name locally.
- Submit via `POST /api/actions/start`.
- On success: toast, close, refresh snapshot.
- On failure: show stderr in the dialog.

### 8.6 Batch create dialog

- Textarea: one line per session, `name: prompt`.
- Parse into a preview table.
- Agent select for all sessions.
- Submit via `POST /api/actions/batch-start`.
- Show per-session results.

### 8.7 Merge dialog

Steps:

1. Choose target branch (required).
2. Click **Preview**.
3. Show:
   - “Merges cleanly” or conflicting files.
   - target and source branch.
4. **Merge** button:
   - disabled if preview is not clean,
   - disabled if target is dirty or agent is running.
5. After merge:
   - show result,
   - offer **Push** as a separate action.

### 8.8 Command palette

`Ctrl+K` / `Cmd+K`:

- New session
- Batch create
- Refresh
- Refresh PR
- Go to Worktrees / Agents / Doctor / Config
- Open selected worktree
- Run agent
- Sync selected
- Merge selected
- Cleanup selected
- Toggle theme

Use `cmdk`.

### 8.9 Keyboard shortcuts

| Key | Action |
|---|---|
| `n` | New session |
| `b` | Batch create |
| `r` | Refresh |
| `p` | Refresh PR |
| `j` / `k` | Move selection |
| `Enter` | Open details |
| `o` | Open worktree |
| `a` | Open with agent |
| `y` | Sync |
| `m` | Merge |
| `x` | Stop |
| `d` | Cleanup |
| `f` | Forget |
| `?` | Help |
| `Esc` | Close dialog / clear selection |
| `Ctrl+K` | Command palette |
| `g` then `w` | Worktrees |
| `g` then `a` | Agents |
| `g` then `d` | Doctor |
| `g` then `c` | Config |

### 8.10 Notifications

- Toasts via `sonner` for action results.
- Desktop notifications via the browser `Notification` API:
  - agent exited,
  - merge finished,
  - PR checks changed.
- Ask permission once, store the choice.

### 8.11 Theme

- `next-themes` with `attribute="class"`.
- Default: dark.
- Toggle in the sidebar and command palette.
- Persist in `localStorage`.

### 8.12 Data layer

TanStack Query:

```text
['snapshot']            -> GET /api/snapshot
['config']              -> GET /api/config
['pr']                  -> GET /api/pr
['logs', name]          -> GET /api/worktrees/:id/logs
['diff', name]          -> GET /api/worktrees/:id/diff
```

Adaptive refresh:

- 2s when any agent is running.
- 10s when idle.
- PR is manual.

Mutations:

- start, batch-start, open, sync, stop, cleanup, forget, reconcile, gc, doctor, merge, push.
- Invalidate `['snapshot']` on success.
- Invalidate `['logs', name]` and `['diff', name]` after actions.

---

## 9. Branding

There is no logo image. Branding is purely typographic:

```tsx
agent<span className="text-primary">wt</span>
```

- **Full wordmark** in the sidebar header, the top of the empty state, and the browser title.
- **Collapsed monogram** (`aw`) when the sidebar is collapsed.
- **Favicon** is an inline SVG data URI with the same monogram, so there is no binary asset to ship or version.
- "wt" is rendered in the amber accent; "agent" inherits the foreground colour.
- Tagline sits under the wordmark in the sidebar: *many agents. one repo.*

This keeps the bundle free of raster assets, keeps the mark crisp at every zoom level, and avoids maintaining light/dark logo variants.

## 10. Phases

### Phase 1 — Foundation

- Add Tailwind, PostCSS, shadcn/ui primitives.
- Add Geist fonts.
- Add theme provider and tokens.
- Add router.
- Build `AppShell`, `Sidebar`, `TopBar`.
- Add GSAP helpers and reduced-motion handling.
- Create the wordmark component and inline SVG favicon.
- Keep the old dashboard temporarily behind the new shell.

### Phase 2 — Dashboard

- Summary cards.
- Worktree list with new columns.
- Details panel with Overview and PR tabs.
- Status badges.
- Empty state with the wordmark.
- Responsive tablet layout.

### Phase 3 — Core workflow

- New session dialog with prompt.
- Action buttons and `...` menu.
- Confirm dialog with typed confirmation.
- Command palette.
- Toasts and desktop notifications.
- Keyboard shortcuts.

### Phase 4 — Logs and diff

- Backend PTY log capture.
- Logs API and download.
- Logs tab with live tail.
- Diff API.
- Diff tab with file list and unified diff.

### Phase 5 — Merge helper

- `merge-tree` preview.
- Merge safety checks.
- Merge dialog.
- Merge action.
- Separate push action.

### Phase 6 — Batch create

- Batch API.
- Batch dialog.
- Per-session results.

### Phase 7 — Polish

- Light theme QA.
- GSAP polish.
- Accessibility audit.
- Frontend tests.
- Backend tests.
- README and screenshots.

---

## 11. Testing

### Frontend

- `vitest` + Testing Library.
- Test:
  - NewSessionDialog validation and submit.
  - MergeDialog preview states.
  - WorktreeList selection and actions.
  - Theme toggle.
  - Command palette filtering.
  - Logs and diff empty states.

### Backend

- Rust tests:
  - `merge_preview` clean and conflict cases.
  - Merge refuses dirty target.
  - Merge refuses running agent.
  - Log path and tail.
  - Diff output.
  - Batch start results.

### Manual QA

- Light and dark themes.
- Tablet width.
- Keyboard-only navigation.
- Reduced motion.
- Pi, Codex, Claude, and a plain shell.
- Windows and Linux.
- Git 2.38+ and older Git error message.

---

## 12. Risks and mitigations

| Risk | Mitigation |
|---|---|
| PTY log capture breaks agent TUI | Test with Pi/Codex/Claude; fall back to supervisor logs |
| `merge-tree` requires Git 2.38+ | Detect version and show a clear error |
| Target branch not checked out | Refuse with instructions |
| Merge conflict leaves state | Report clearly; never auto-abort |
| Tailwind/shadcn bundle size | Tree-shake, import only used primitives |
| GSAP bundle size | Import only `gsap` core and needed plugins |
| Geist font availability | Fallback to system fonts |
| Windows terminal differences | Keep external terminal behavior unchanged |
| Desktop notifications blocked | Graceful fallback to toasts |
| Wordmark legibility at small sizes | Monogram fallback when the sidebar is collapsed |

---

## 13. Acceptance criteria

- `npm run build` passes.
- `cargo test --all-targets` passes.
- `cargo clippy --all-targets --all-features -- -D warnings` passes.
- Light and dark themes work.
- Sidebar collapses and persists.
- Summary cards show correct counts.
- Worktree list shows name, branch, status, clean, ahead/behind, PR.
- Details panel shows Overview, PR, Logs, Diff.
- New session dialog creates a session with a prompt.
- Batch create creates multiple sessions.
- Logs tail and download work.
- Diff shows file list and unified diff.
- Merge preview shows clean or conflicts.
- Merge refuses dirty target or running agent.
- Merge is local only; push is separate.
- Command palette and keyboard shortcuts work.
- Toasts and desktop notifications work.
- Tablet layout works.
- No console errors.
- README updated with screenshots and workflow.

---

## 14. Open questions

1. **Log capture:** confirm PTY-based capture is acceptable, or start with supervisor-only logs.
2. **Batch format:** `name: prompt` per line is the proposed format. Is that enough?
3. **Push remote:** default to `origin`, with an override?
4. **Desktop notifications:** enable by default after permission, or opt-in?
5. **Branding:** the wordmark is the only mark; no logo asset is shipped.

---

## 15. Immediate next steps

1. Add Tailwind, shadcn/ui, fonts, router, TanStack Query, GSAP.
2. Create the wordmark component and inline SVG favicon.
3. Build the app shell and theme.
4. Replace the current dashboard with the new layout.
5. Add the prompt field and logs/diff tabs.
6. Add the merge preview and batch create.
