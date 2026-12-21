const relative = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' })

export function formatRelativeTime(seconds: number | null | undefined) {
  if (!seconds) return '—'
  const now = Math.floor(Date.now() / 1000)
  const delta = seconds - now
  const abs = Math.abs(delta)
  if (abs < 60) return relative.format(Math.round(delta), 'second')
  if (abs < 3600) return relative.format(Math.round(delta / 60), 'minute')
  if (abs < 86_400) return relative.format(Math.round(delta / 3600), 'hour')
  if (abs < 2_592_000) return relative.format(Math.round(delta / 86_400), 'day')
  if (abs < 31_536_000)
    return relative.format(Math.round(delta / 2_592_000), 'month')
  return relative.format(Math.round(delta / 31_536_000), 'year')
}

export function formatDuration(seconds: number) {
  if (seconds < 60) return `${Math.max(0, Math.floor(seconds))}s`
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes}m`
  const hours = Math.floor(minutes / 60)
  const rest = minutes % 60
  if (hours < 24) return rest ? `${hours}h ${rest}m` : `${hours}h`
  const days = Math.floor(hours / 24)
  const restHours = hours % 24
  return restHours ? `${days}d ${restHours}h` : `${days}d`
}

export function shortSha(sha: string | null | undefined) {
  if (!sha) return '—'
  return sha.slice(0, 7)
}

export function formatAheadBehind(
  ahead: number | null | undefined,
  behind: number | null | undefined,
) {
  if (ahead == null && behind == null) return '—'
  const parts: string[] = []
  if (ahead) parts.push(`↑${ahead}`)
  if (behind) parts.push(`↓${behind}`)
  return parts.length ? parts.join(' ') : 'synced'
}

export function formatRuntime(
  status: string,
  createdAt: number | null | undefined,
) {
  if (status !== 'running' || !createdAt) return '—'
  const now = Math.floor(Date.now() / 1000)
  return formatDuration(Math.max(0, now - createdAt))
}
