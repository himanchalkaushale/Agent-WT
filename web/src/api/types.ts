export interface RepoInfo {
  name: string
  root: string
  common_dir: string
  base_branch: string | null
  remote: string | null
}

export interface PrStatus {
  provider: string
  number: number
  title: string
  state: string
  url: string
  checks: string | null
  review: string | null
  mergeable: string | null
  base_ref: string | null
  head_ref: string | null
  updated_at: number | null
}

export interface WorktreeInfo {
  id: string
  name: string
  managed: boolean
  platform: string
  branch: string | null
  base: string | null
  path: string
  present: boolean
  clean: boolean | null
  agent_status: string
  agent: string | null
  head: string | null
  ahead: number | null
  behind: number | null
  created_at: number | null
  last_sync_at: number | null
  last_result: string | null
  last_commit_at: number | null
  pr: PrStatus | null
  pr_reason: string | null
}

export interface AgentInfo {
  name: string
  executable: string
  resolved: string | null
  available: boolean
  priority: number
  aliases: string[]
  workdir: string | null
  env_keys: string[]
}

export interface DoctorReport {
  repository: string
  terminal: string | null
  agents_found: AgentInfo[]
  agents_missing: string[]
  selected_agent: string | null
  warnings: string[]
  issues: string[]
}

export interface Snapshot {
  repo: RepoInfo
  worktrees: WorktreeInfo[]
  agents: AgentInfo[]
  doctor: DoctorReport
  generated_at: number
}

export interface PrLookup {
  status: PrStatus | null
  reason: string | null
}

export interface ActionResult {
  ok: boolean
  code: number | null
  stdout: string
  stderr: string
}

export interface DiffFile {
  path: string
  added: number
  removed: number
  untracked: boolean
}

export interface DiffResult {
  stat: string
  patch: string
  base: string
  files: DiffFile[]
}

export interface MergePreview {
  clean: boolean
  conflicts: string[]
  target: string
  branch: string
  tree: string | null
  target_path: string
}

export interface LogsResponse {
  lines: string[]
  path: string | null
  truncated: boolean
}

export interface BatchStartRequest {
  sessions: Array<{
    name: string
    agent?: string
    base?: string
    remote?: string
    no_launch?: boolean
    prompt?: string
  }>
}

export interface BatchStartResult {
  results: Array<{
    name: string
    ok: boolean
    stdout: string
    stderr: string
  }>
}
