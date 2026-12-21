import { Badge } from '@/components/ui/badge'
import { InfoTooltip } from '@/components/common/info-tooltip'
import type { PrStatus } from '@/api/types'

function statusHint(status: string): string {
  switch (status) {
    case 'running':
      return 'The agent process is running in this worktree.'
    case 'stale-runner':
    case 'stale-runner-cleared':
      return 'The agent terminal is gone. Nothing is attached to this session.'
    case 'exited':
    case 'exited:0':
      return 'The agent process exited. Nothing is attached to this session.'
    case 'stopped':
    case 'stop-requested':
    case 'force-stop-requested':
      return 'The agent was stopped. The worktree and branch are kept.'
    case 'external':
      return 'A Git worktree that agentwt does not manage. It is read-only here.'
    case 'created':
      return 'The session was created but no agent is running.'
    default:
      return `Agent status: ${status}.`
  }
}

export function AgentStatusBadge({ status }: { status: string }) {
  const hint = statusHint(status)
  const badge = (() => {
    switch (status) {
      case 'running':
        return <Badge variant="success">running</Badge>
      case 'stale-runner':
      case 'stale-runner-cleared':
        // The agent's terminal is gone. Nothing is attached any more; an earlier
        // build left the record behind, so show that instead of a raw status.
        return <Badge variant="muted">closed</Badge>
      case 'exited':
      case 'exited:0':
        return <Badge variant="muted">closed</Badge>
      case 'stopped':
      case 'stop-requested':
      case 'force-stop-requested':
        return <Badge variant="muted">stopped</Badge>
      case 'external':
        return <Badge variant="outline">external</Badge>
      default:
        // `exited:<code>` and anything else that is not running or stopped just
        // means no agent is attached.
        if (status.startsWith('exited')) {
          return <Badge variant="muted">closed</Badge>
        }
        return <Badge variant="muted">{status}</Badge>
    }
  })()

  return (
    <InfoTooltip content={hint} className="inline-flex hover:no-underline">
      {badge}
    </InfoTooltip>
  )
}

export function CleanBadge({ clean }: { clean: boolean | null }) {
  const hint =
    clean === true
      ? 'No uncommitted changes in this worktree.'
      : clean === false
        ? 'This worktree has uncommitted changes.'
        : 'Cleanliness has not been checked.'
  const badge =
    clean === true ? (
      <Badge variant="success">clean</Badge>
    ) : clean === false ? (
      <Badge variant="destructive">dirty</Badge>
    ) : (
      <Badge variant="muted">unknown</Badge>
    )
  return (
    <InfoTooltip content={hint} className="inline-flex hover:no-underline">
      {badge}
    </InfoTooltip>
  )
}

export function PrBadge({ pr }: { pr: PrStatus | null }) {
  if (!pr) {
    return (
      <InfoTooltip content="No pull/merge request found for this branch.">
        <span className="text-muted-foreground">—</span>
      </InfoTooltip>
    )
  }
  const state = pr.state.toLowerCase()
  const variant =
    state === 'open'
      ? 'success'
      : state === 'merged'
        ? 'secondary'
        : state === 'draft'
          ? 'muted'
          : 'destructive'
  return (
    <InfoTooltip
      content={`Pull request #${pr.number} is ${state}.`}
      className="inline-flex hover:no-underline"
    >
      <Badge variant={variant}>
        #{pr.number} {state}
      </Badge>
    </InfoTooltip>
  )
}
