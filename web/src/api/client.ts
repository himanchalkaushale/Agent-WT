import type {
  ActionResult,
  BatchStartRequest,
  BatchStartResult,
  DiffResult,
  LogsResponse,
  MergePreview,
  PrLookup,
  Snapshot,
} from './types'

const params = new URLSearchParams(window.location.search)

/** Thrown when the server rejects the token, so the UI can explain it. */
export class AuthError extends Error {
  constructor(message: string) {
    super(message)
    this.name = 'AuthError'
  }
}

export const TOKEN_STORAGE_KEY = 'agentwt-token'

// A `?token=` in the URL is the authoritative value and is read once at load.
// Falling back to storage on every request would block a recovery: after the
// server restarts, the stale stored token would keep being resent and no page
// could ever get past the 401.
let token: string = params.get('token') ?? sessionStorage.getItem(TOKEN_STORAGE_KEY) ?? ''

/** Store a token the user supplied and use it for subsequent requests. */
export function setToken(next: string) {
  token = next.trim()
  if (token) {
    sessionStorage.setItem(TOKEN_STORAGE_KEY, token)
  } else {
    sessionStorage.removeItem(TOKEN_STORAGE_KEY)
  }
}

/** True when a token came from `?token=` in the URL, which outranks storage. */
export const tokenFromUrl = params.has('token')

export function currentToken() {
  return token
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      'X-Agentwt-Token': token,
      ...(init?.headers ?? {}),
    },
  })
  if (!response.ok) {
    const body = (await response.json().catch(() => null)) as
      | { error?: string }
      | null
    const message = body?.error ?? `request failed: ${response.status}`
    // A 401 means the token is missing or stale, which happens whenever the
    // server is restarted: each `agentwt serve` mints a fresh token, and the
    // old one is cached in sessionStorage. That is not a bug the user can read
    // out of "missing or invalid token", so surface it as its own error type.
    if (response.status === 401) {
      throw new AuthError(message)
    }
    throw new Error(message)
  }
  return (await response.json()) as T
}

export const api = {
  snapshot: () => request<Snapshot>('/api/snapshot'),
  pr: () => request<Record<string, PrLookup>>('/api/pr'),
  logs: (name: string, lines = 200) =>
    request<LogsResponse>(
      `/api/worktrees/${encodeURIComponent(name)}/logs?lines=${lines}`,
    ),
  diff: (name: string) =>
    request<DiffResult>(`/api/worktrees/${encodeURIComponent(name)}/diff`),
  start: (body: {
    name: string
    agent?: string
    base?: string
    remote?: string
    no_launch?: boolean
    prompt?: string
  }) =>
    request<ActionResult>('/api/actions/start', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  batchStart: (body: BatchStartRequest) =>
    request<BatchStartResult>('/api/actions/batch-start', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  open: (body: { name: string; agent?: boolean }) =>
    request<ActionResult>('/api/actions/open', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  sync: (body: { name: string }) =>
    request<ActionResult>('/api/actions/sync', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  stop: (body: { name: string; force?: boolean }) =>
    request<ActionResult>('/api/actions/stop', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  cleanup: (body: {
    name: string
    keep_branch?: boolean
    force_unmerged?: boolean
    force_dirty?: boolean
    stop?: boolean
    discard?: boolean
  }) =>
    request<ActionResult>('/api/actions/cleanup', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  forget: (body: { name: string }) =>
    request<ActionResult>('/api/actions/forget', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  reconcile: (body: { drop_stale?: boolean; prune?: boolean }) =>
    request<ActionResult>('/api/actions/reconcile', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  gc: () =>
    request<ActionResult>('/api/actions/gc', {
      method: 'POST',
      body: '{}',
    }),
  doctor: (body: { repair?: boolean }) =>
    request<ActionResult>('/api/actions/doctor', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  mergePreview: (body: { name: string; target: string }) =>
    request<MergePreview>('/api/actions/merge/preview', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  merge: (body: { name: string; target: string }) =>
    request<ActionResult>('/api/actions/merge', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  push: (body: { name: string; target: string; remote?: string }) =>
    request<ActionResult>('/api/actions/push', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
}
