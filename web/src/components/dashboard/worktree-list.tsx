import { useState } from 'react'
import {
  Bot,
  ExternalLink,
  MoreHorizontal,
  RefreshCw,
  Square,
  Trash2,
  Unplug,
} from 'lucide-react'
import { toast } from 'sonner'

import { api } from '@/api/client'
import { useActionMutation } from '@/api/queries'
import type { ActionResult, WorktreeInfo } from '@/api/types'
import { useAppDialogs } from '@/components/app-dialogs'
import { ConfirmDialog } from '@/components/common/confirm-dialog'
import { EmptyState } from '@/components/common/empty-state'
import { InfoTooltip } from '@/components/common/info-tooltip'
import {
  AgentStatusBadge,
  CleanBadge,
  PrBadge,
} from '@/components/common/status-badge'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'
import { formatAheadBehind } from '@/lib/format'
import { friendlyActionError } from '@/lib/errors'
import { cn } from '@/lib/utils'

interface WorktreeListProps {
  worktrees: WorktreeInfo[]
  selected: string | null
  onSelect: (name: string) => void
}

type ConfirmAction = 'stop' | 'cleanup' | 'discard' | 'forget'

function notify(
  label: string,
  result: ActionResult,
  options?: { onDiscard?: () => void },
) {
  if (result.ok) {
    toast.success(`${label} complete`, {
      description: result.stdout || undefined,
    })
    return
  }
  const raw = result.stderr || result.stdout
  const description = friendlyActionError(raw)
  const canDiscard =
    /dirty|not merged|still exists|running agent|is still running/i.test(raw)
  if (options?.onDiscard && canDiscard) {
    toast.error(`${label} failed`, {
      description,
      action: { label: 'Discard instead', onClick: options.onDiscard },
    })
  } else {
    toast.error(`${label} failed`, { description })
  }
}

export function WorktreeList({
  worktrees,
  selected,
  onSelect,
}: WorktreeListProps) {
  const { openNewSession } = useAppDialogs()
  const [confirm, setConfirm] = useState<{
    action: ConfirmAction
    name: string
  } | null>(null)

  const openMutation = useActionMutation(api.open, {
    onSuccess: (result) => notify('Open', result),
    onError: (error) =>
      toast.error('Open failed', {
        description: friendlyActionError(error.message),
      }),
  })
  const syncMutation = useActionMutation(api.sync, {
    onSuccess: (result) => notify('Sync', result),
    onError: (error) =>
      toast.error('Sync failed', {
        description: friendlyActionError(error.message),
      }),
  })
  const stopMutation = useActionMutation(api.stop, {
    onSuccess: (result) => notify('Stop', result),
    onError: (error) =>
      toast.error('Stop failed', {
        description: friendlyActionError(error.message),
      }),
  })
  const cleanupMutation = useActionMutation(api.cleanup, {
    onSuccess: (result, variables) =>
      notify(variables.discard ? 'Discard' : 'Cleanup', result, {
        onDiscard: () =>
          setConfirm({ action: 'discard', name: variables.name }),
      }),
    onError: (error) =>
      toast.error('Cleanup failed', {
        description: friendlyActionError(error.message),
      }),
  })
  const forgetMutation = useActionMutation(api.forget, {
    onSuccess: (result, variables) =>
      notify('Forget', result, {
        onDiscard: () =>
          setConfirm({ action: 'discard', name: variables.name }),
      }),
    onError: (error) =>
      toast.error('Forget failed', {
        description: friendlyActionError(error.message),
      }),
  })

  if (worktrees.length === 0) {
    return (
      <EmptyState
        title="No sessions yet"
        description="Create an isolated worktree and launch an agent. Many agents. One repo. Zero collisions."
        action={
          <Button onClick={openNewSession}>Create your first session</Button>
        }
      />
    )
  }

  function confirmAction() {
    if (!confirm) return
    const { action, name } = confirm
    if (action === 'stop') stopMutation.mutate({ name })
    if (action === 'cleanup') {
      // The confirmation already told the user the agent will be stopped, so
      // pass --stop rather than making them run two commands. A dirty worktree
      // cannot be cleaned up safely, so the confirmation offers Discard and
      // this branch performs it.
      const target = worktrees.find((item) => item.name === name)
      if (target?.clean === false) {
        cleanupMutation.mutate({ name, discard: true })
      } else {
        cleanupMutation.mutate({
          name,
          stop: target?.agent_status === 'running',
        })
      }
    }
    if (action === 'discard') {
      // One explicit choice to throw the session away: stops the agent and
      // authorizes dirty/unmerged removal.
      cleanupMutation.mutate({ name, discard: true })
    }
    if (action === 'forget') forgetMutation.mutate({ name })
    setConfirm(null)
  }

  const confirmTarget = confirm
    ? worktrees.find((item) => item.name === confirm.name)
    : undefined
  const confirmRunning = confirmTarget?.agent_status === 'running'

  const confirmCopy: Record<
    ConfirmAction,
    { title: string; description: string; label: string }
  > = {
    stop: {
      title: 'Stop the agent?',
      description:
        'The agent process is stopped. The worktree and branch are kept.',
      label: 'Stop agent',
    },
    cleanup: {
      title: 'Remove this worktree?',
      description: confirmRunning
        ? confirmTarget?.clean === false
          ? `The agent for “${confirm?.name}” is running and the worktree has uncommitted changes. This stops the agent and discards the worktree, branch, and changes.`
          : `The agent for “${confirm?.name}” is running. This stops it, then removes the worktree. The branch is kept.`
        : confirmTarget?.clean === false
          ? 'This worktree has uncommitted changes, so Cleanup would be refused. Discard removes the worktree and branch and throws those changes away.'
          : 'The worktree is removed and the branch is kept. This is refused if the worktree is dirty or the branch is unmerged — use Discard for those.',
      label: confirmRunning
        ? confirmTarget?.clean === false
          ? 'Stop agent and discard'
          : 'Stop agent and remove'
        : confirmTarget?.clean === false
          ? 'Discard instead'
          : 'Remove worktree',
    },
    discard: {
      title: 'Discard this session?',
      description:
        'Stops any running agent and deletes the worktree and branch, throwing away uncommitted and unmerged work. This cannot be undone.',
      label: 'Discard everything',
    },
    forget: {
      title: 'Forget this session?',
      description:
        'The stale session record is removed. The branch is kept.',
      label: 'Forget session',
    },
  }

  return (
    <>
      <div className="overflow-hidden rounded-xl border bg-card">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>
                <InfoTooltip content="Session name and whether it is managed or external.">
                  Name
                </InfoTooltip>
              </TableHead>
              <TableHead className="hidden md:table-cell">
                <InfoTooltip content="Git branch checked out in the worktree.">
                  Branch
                </InfoTooltip>
              </TableHead>
              <TableHead>
                <InfoTooltip content="Agent status: running, created, closed, or external.">
                  Status
                </InfoTooltip>
              </TableHead>
              <TableHead className="hidden sm:table-cell">
                <InfoTooltip content="Whether the worktree has uncommitted changes.">
                  Clean
                </InfoTooltip>
              </TableHead>
              <TableHead className="hidden lg:table-cell">
                <InfoTooltip content="Ahead/behind counts relative to the base branch.">
                  Sync
                </InfoTooltip>
              </TableHead>
              <TableHead className="hidden lg:table-cell">
                <InfoTooltip content="Pull/merge request state for this branch.">
                  PR
                </InfoTooltip>
              </TableHead>
              <TableHead className="w-[120px] text-right">
                <InfoTooltip content="Open, launch an agent, or manage this session.">
                  Actions
                </InfoTooltip>
              </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {worktrees.map((worktree) => (
              <TableRow
                key={worktree.id}
                data-state={selected === worktree.name ? 'selected' : undefined}
                className="cursor-pointer"
                onClick={() => onSelect(worktree.name)}
              >
                <TableCell>
                  <div className="flex flex-col">
                    <span className="font-medium">{worktree.name}</span>
                    <span className="font-mono text-[13px] text-muted-foreground md:hidden">
                      {worktree.branch ?? '—'}
                    </span>
                  </div>
                </TableCell>
                <TableCell className="hidden font-mono text-[13px] text-muted-foreground md:table-cell">
                  {worktree.branch ?? '—'}
                </TableCell>
                <TableCell>
                  <AgentStatusBadge status={worktree.agent_status} />
                </TableCell>
                <TableCell className="hidden sm:table-cell">
                  <CleanBadge clean={worktree.clean} />
                </TableCell>
                <TableCell className="hidden font-mono text-[13px] text-muted-foreground lg:table-cell">
                  {formatAheadBehind(worktree.ahead, worktree.behind)}
                </TableCell>
                <TableCell className="hidden lg:table-cell">
                  <PrBadge pr={worktree.pr} />
                </TableCell>
                <TableCell
                  className="text-right"
                  onClick={(event) => event.stopPropagation()}
                >
                  <div className="flex items-center justify-end gap-1">
                    {!worktree.managed ? (
                      <InfoTooltip content="External worktrees are read-only in agentwt.">
                        <span className="text-[13px] font-medium text-muted-foreground">
                          read-only
                        </span>
                      </InfoTooltip>
                    ) : worktree.present === false ? (
                      <>
                        <InfoTooltip content="The worktree directory is missing. Only Forget is available.">
                          <span className="text-[13px] font-medium text-muted-foreground">
                            stale
                          </span>
                        </InfoTooltip>
                        <DropdownMenu>
                          <DropdownMenuTrigger asChild>
                            <Button
                              variant="ghost"
                              size="icon"
                              aria-label={`More actions for ${worktree.name}`}
                              title="More actions"
                            >
                              <MoreHorizontal className="h-4 w-4" />
                            </Button>
                          </DropdownMenuTrigger>
                          <DropdownMenuContent align="end" className="w-48">
                            <DropdownMenuLabel>{worktree.name}</DropdownMenuLabel>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem
                              className={cn(
                                'text-destructive focus:text-destructive',
                              )}
                              onClick={() =>
                                setConfirm({
                                  action: 'forget',
                                  name: worktree.name,
                                })
                              }
                            >
                              <Unplug className="h-4 w-4" />
                              Forget stale record
                            </DropdownMenuItem>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </>
                    ) : (
                      <>
                        <Tooltip>
                          <TooltipTrigger asChild>
                            <Button
                              variant="ghost"
                              size="icon"
                              aria-label={`Open ${worktree.name}`}
                              onClick={() =>
                                openMutation.mutate({ name: worktree.name })
                              }
                            >
                              <ExternalLink className="h-4 w-4" />
                            </Button>
                          </TooltipTrigger>
                          <TooltipContent>
                            Open this worktree in a terminal.
                          </TooltipContent>
                        </Tooltip>
                        <Tooltip>
                          <TooltipTrigger asChild>
                            <Button
                              variant="ghost"
                              size="icon"
                              aria-label={`Open ${worktree.name} with agent`}
                              onClick={() =>
                                openMutation.mutate({
                                  name: worktree.name,
                                  agent: true,
                                })
                              }
                            >
                              <Bot className="h-4 w-4" />
                            </Button>
                          </TooltipTrigger>
                          <TooltipContent>
                            Open this worktree and launch its recorded agent.
                          </TooltipContent>
                        </Tooltip>
                        <DropdownMenu>
                          <DropdownMenuTrigger asChild>
                            <Button
                              variant="ghost"
                              size="icon"
                              aria-label={`More actions for ${worktree.name}`}
                              title="More actions"
                            >
                              <MoreHorizontal className="h-4 w-4" />
                            </Button>
                          </DropdownMenuTrigger>
                          <DropdownMenuContent align="end" className="w-48">
                            <DropdownMenuLabel>{worktree.name}</DropdownMenuLabel>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem
                              onClick={() =>
                                syncMutation.mutate({ name: worktree.name })
                              }
                            >
                              <RefreshCw className="h-4 w-4" />
                              Sync
                            </DropdownMenuItem>
                            <DropdownMenuItem
                              onClick={() =>
                                setConfirm({
                                  action: 'stop',
                                  name: worktree.name,
                                })
                              }
                            >
                              <Square className="h-4 w-4" />
                              Stop
                            </DropdownMenuItem>
                            <DropdownMenuSeparator />
                            <DropdownMenuItem
                              className={cn(
                                'text-destructive focus:text-destructive',
                              )}
                              onClick={() =>
                                setConfirm({
                                  action: 'cleanup',
                                  name: worktree.name,
                                })
                              }
                            >
                              <Trash2 className="h-4 w-4" />
                              Cleanup
                            </DropdownMenuItem>
                            <DropdownMenuItem
                              className={cn(
                                'text-destructive focus:text-destructive',
                              )}
                              onClick={() =>
                                setConfirm({
                                  action: 'discard',
                                  name: worktree.name,
                                })
                              }
                            >
                              <Trash2 className="h-4 w-4" />
                              Discard session
                            </DropdownMenuItem>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </>
                    )}
                  </div>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </div>

      <ConfirmDialog
        open={confirm !== null}
        onOpenChange={(open) => {
          if (!open) setConfirm(null)
        }}
        title={confirm ? confirmCopy[confirm.action].title : ''}
        description={confirm ? confirmCopy[confirm.action].description : ''}
        confirmLabel={confirm ? confirmCopy[confirm.action].label : 'Confirm'}
        destructive={confirm?.action !== 'stop'}
        onConfirm={confirmAction}
      />
    </>
  )
}
