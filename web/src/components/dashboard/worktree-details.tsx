import { lazy, Suspense } from 'react'
import {
  Bot,
  ExternalLink,
  GitMerge,
  RefreshCw,
  Settings2,
} from 'lucide-react'
import { toast } from 'sonner'

import { api } from '@/api/client'
import { useActionMutation } from '@/api/queries'
import type { ActionResult, WorktreeInfo } from '@/api/types'
import { InfoTooltip } from '@/components/common/info-tooltip'
import {
  AgentStatusBadge,
  CleanBadge,
  PrBadge,
} from '@/components/common/status-badge'
import { LogsTab } from '@/components/details/logs-tab'
import { MergeDialog } from '@/components/merge/merge-dialog'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Separator } from '@/components/ui/separator'
import { Skeleton } from '@/components/ui/skeleton'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import {
  formatAheadBehind,
  formatRelativeTime,
  formatRuntime,
  shortSha,
} from '@/lib/format'
import { friendlyActionError } from '@/lib/errors'

// The diff viewer pulls in Prism and its language grammars. Load it only when
// the Diff tab is opened so the dashboard's initial bundle stays small.
const DiffTab = lazy(() =>
  import('@/components/details/diff-tab').then((module) => ({
    default: module.DiffTab,
  })),
)

interface WorktreeDetailsProps {
  worktree: WorktreeInfo | null
  mergeOpen: boolean
  onMergeOpenChange: (open: boolean) => void
}

function notify(label: string, result: ActionResult) {
  if (result.ok) {
    toast.success(`${label} complete`, {
      description: result.stdout || undefined,
    })
  } else {
    toast.error(`${label} failed`, {
      description: friendlyActionError(result.stderr || result.stdout),
    })
  }
}

function DetailRow({
  label,
  hint,
  children,
}: {
  label: string
  hint?: string
  children: React.ReactNode
}) {
  const labelNode = (
    <span className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
      {label}
    </span>
  )
  return (
    <div className="flex items-start justify-between gap-4 py-2">
      {hint ? <InfoTooltip content={hint}>{labelNode}</InfoTooltip> : labelNode}
      <span className="min-w-0 text-right text-sm">{children}</span>
    </div>
  )
}

export function WorktreeDetails({
  worktree,
  mergeOpen,
  onMergeOpenChange,
}: WorktreeDetailsProps) {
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

  if (!worktree) {
    return (
      <Card className="flex h-full min-h-[320px] items-center justify-center">
        <CardContent className="p-6 text-center text-sm text-muted-foreground">
          Select a worktree to see its details.
        </CardContent>
      </Card>
    )
  }

  return (
    <>
      <Card className="flex h-full flex-col">
        <CardHeader className="space-y-3">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0">
              <CardTitle className="truncate text-base">
                {worktree.name}
              </CardTitle>
              <InfoTooltip content="Git branch checked out in this worktree.">
                <p className="mt-1 truncate font-mono text-[13px] text-muted-foreground">
                  {worktree.branch ?? '—'}
                </p>
              </InfoTooltip>
            </div>
            <AgentStatusBadge status={worktree.agent_status} />
          </div>
          <div className="flex flex-wrap gap-2">
            {worktree.managed && worktree.present !== false ? (
              <>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() =>
                        openMutation.mutate({ name: worktree.name })
                      }
                    >
                      <ExternalLink className="h-4 w-4" />
                      Open
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    Open this worktree in a terminal.
                  </TooltipContent>
                </Tooltip>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() =>
                        openMutation.mutate({
                          name: worktree.name,
                          agent: true,
                        })
                      }
                    >
                      <Bot className="h-4 w-4" />
                      Agent
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    Open this worktree and launch its recorded agent.
                  </TooltipContent>
                </Tooltip>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() =>
                        syncMutation.mutate({ name: worktree.name })
                      }
                    >
                      <RefreshCw className="h-4 w-4" />
                      Sync
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    Rebase this session onto its recorded base branch.
                  </TooltipContent>
                </Tooltip>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => onMergeOpenChange(true)}
                    >
                      <GitMerge className="h-4 w-4" />
                      Merge
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    Preview and merge this branch into a target branch.
                  </TooltipContent>
                </Tooltip>
              </>
            ) : (
              <InfoTooltip
                content={
                  worktree.managed
                    ? 'The worktree directory is missing. Use Forget in the session list to drop the stale record.'
                    : 'External worktrees are read-only in agentwt.'
                }
              >
                <span className="text-xs text-muted-foreground">
                  {worktree.managed
                    ? 'Worktree directory is missing. Use Forget in the session list to drop the stale record.'
                    : 'External worktree (read-only).'}
                </span>
              </InfoTooltip>
            )}
          </div>
        </CardHeader>

        <Separator />

        <CardContent className="flex-1 p-5">
          <Tabs defaultValue="overview" className="flex h-full flex-col">
            <TabsList className="grid w-full grid-cols-4">
              <Tooltip>
                <TooltipTrigger asChild>
                  <TabsTrigger value="overview">Overview</TabsTrigger>
                </TooltipTrigger>
                <TooltipContent>
                  Session metadata, Git state, and the last result.
                </TooltipContent>
              </Tooltip>
              <Tooltip>
                <TooltipTrigger asChild>
                  <TabsTrigger value="pr">PR</TabsTrigger>
                </TooltipTrigger>
                <TooltipContent>
                  Pull/merge request status for this branch.
                </TooltipContent>
              </Tooltip>
              <Tooltip>
                <TooltipTrigger asChild>
                  <TabsTrigger value="logs">Logs</TabsTrigger>
                </TooltipTrigger>
                <TooltipContent>
                  Supervisor output for this session.
                </TooltipContent>
              </Tooltip>
              <Tooltip>
                <TooltipTrigger asChild>
                  <TabsTrigger value="diff">Diff</TabsTrigger>
                </TooltipTrigger>
                <TooltipContent>
                  Review the changes in this worktree against its base.
                </TooltipContent>
              </Tooltip>
            </TabsList>

            <TabsContent value="overview" className="mt-4 flex-1">
              <div className="divide-y">
                <DetailRow
                  label="Path"
                  hint="Absolute path to the worktree on disk."
                >
                  <span className="break-all font-mono text-xs">
                    {worktree.path}
                  </span>
                </DetailRow>
                <DetailRow
                  label="Base"
                  hint="Branch this session was created from and is compared against."
                >
                  <span className="font-mono text-xs">
                    {worktree.base ?? '—'}
                  </span>
                </DetailRow>
                <DetailRow
                  label="Agent"
                  hint="Agent adapter recorded for this session."
                >
                  <span className="font-mono text-xs">
                    {worktree.agent ?? '—'}
                  </span>
                </DetailRow>
                <DetailRow
                  label="Clean"
                  hint="Whether the worktree has uncommitted changes."
                >
                  <CleanBadge clean={worktree.clean} />
                </DetailRow>
                <DetailRow
                  label="Sync"
                  hint="Ahead/behind counts relative to the base branch."
                >
                  <span className="font-mono text-xs">
                    {formatAheadBehind(worktree.ahead, worktree.behind)}
                  </span>
                </DetailRow>
                <DetailRow
                  label="Head"
                  hint="Current commit checked out in the worktree."
                >
                  <span className="font-mono text-xs">
                    {shortSha(worktree.head)}
                  </span>
                </DetailRow>
                <DetailRow
                  label="Last commit"
                  hint="When the worktree last received a commit."
                >
                  {formatRelativeTime(worktree.last_commit_at)}
                </DetailRow>
                <DetailRow
                  label="Runtime"
                  hint="How long the agent has been running."
                >
                  {formatRuntime(worktree.agent_status, worktree.created_at)}
                </DetailRow>
                <DetailRow
                  label="Last sync"
                  hint="When this session was last synchronized with its base."
                >
                  {formatRelativeTime(worktree.last_sync_at)}
                </DetailRow>
                <DetailRow
                  label="PR"
                  hint="Pull/merge request state for this branch."
                >
                  <PrBadge pr={worktree.pr} />
                </DetailRow>
              </div>

              {worktree.last_result ? (
                <div className="mt-4 rounded-lg border bg-muted/40 p-3">
                  <InfoTooltip content="The last recorded agent or session result.">
                    <p className="mb-1 text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                      Last result
                    </p>
                  </InfoTooltip>
                  <pre className="whitespace-pre-wrap break-words font-mono text-xs">
                    {worktree.last_result}
                  </pre>
                </div>
              ) : null}
            </TabsContent>

            <TabsContent value="pr" className="mt-4 flex-1">
              {worktree.pr ? (
                <div className="space-y-4">
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <p className="text-sm font-medium">
                        #{worktree.pr.number} {worktree.pr.title}
                      </p>
                      <p className="mt-1 text-[13px] text-muted-foreground">
                        {worktree.pr.provider} · {worktree.pr.state}
                      </p>
                    </div>
                    <PrBadge pr={worktree.pr} />
                  </div>
                  <div className="divide-y">
                    <DetailRow label="Checks">
                      {worktree.pr.checks ?? '—'}
                    </DetailRow>
                    <DetailRow label="Review">
                      {worktree.pr.review ?? '—'}
                    </DetailRow>
                    <DetailRow label="Mergeable">
                      {worktree.pr.mergeable ?? '—'}
                    </DetailRow>
                    <DetailRow label="Base">
                      <span className="font-mono text-xs">
                        {worktree.pr.base_ref ?? '—'}
                      </span>
                    </DetailRow>
                    <DetailRow label="Head">
                      <span className="font-mono text-xs">
                        {worktree.pr.head_ref ?? '—'}
                      </span>
                    </DetailRow>
                    <DetailRow label="Updated">
                      {formatRelativeTime(worktree.pr.updated_at)}
                    </DetailRow>
                  </div>
                  <Button asChild variant="outline" size="sm">
                    <a
                      href={worktree.pr.url}
                      target="_blank"
                      rel="noreferrer noopener"
                      title="Open this pull request in a new tab."
                    >
                      <ExternalLink className="h-4 w-4" />
                      Open PR
                    </a>
                  </Button>
                </div>
              ) : (
                <div className="rounded-lg border border-dashed p-6 text-center">
                  <Settings2 className="mx-auto mb-2 h-5 w-5 text-muted-foreground" />
                  <p className="text-sm font-medium">No pull request found</p>
                  <p className="mt-1 text-[13px] text-muted-foreground">
                    {worktree.pr_reason ??
                      'Push the branch and open a PR to see status here.'}
                  </p>
                </div>
              )}
            </TabsContent>

            <TabsContent value="logs" className="mt-4 flex-1">
              <LogsTab
                name={worktree.name}
                running={worktree.agent_status === 'running'}
              />
            </TabsContent>

            <TabsContent value="diff" className="mt-4 flex-1">
              <Suspense fallback={<Skeleton className="h-64 w-full" />}>
                <DiffTab name={worktree.name} />
              </Suspense>
            </TabsContent>
          </Tabs>
        </CardContent>
      </Card>

      <MergeDialog
        worktree={worktree}
        open={mergeOpen}
        onOpenChange={onMergeOpenChange}
      />
    </>
  )
}