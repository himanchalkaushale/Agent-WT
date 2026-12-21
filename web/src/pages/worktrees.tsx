import { useEffect, useRef, useState } from 'react'
import {
  Keyboard,
  Layers,
  Moon,
  Plus,
  RefreshCw,
  Sun,
} from 'lucide-react'
import { useTheme } from 'next-themes'
import { useNavigate, useParams } from 'react-router-dom'
import { toast } from 'sonner'

import { useSnapshot } from '@/api/queries'
import { useAppDialogs } from '@/components/app-dialogs'
import { InfoTooltip } from '@/components/common/info-tooltip'
import { SnapshotError } from '@/components/common/snapshot-error'
import { SummaryCards } from '@/components/dashboard/summary-cards'
import { WorktreeDetails } from '@/components/dashboard/worktree-details'
import { WorktreeList } from '@/components/dashboard/worktree-list'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { useKeyboardShortcuts } from '@/hooks/use-keyboard-shortcuts'
import { notifyDesktop, requestNotificationPermission } from '@/lib/notifications'

const previousStatus = new Map<string, string>()

export function WorktreesPage() {
  const { name } = useParams()
  const navigate = useNavigate()
  const { data, isLoading, error, refetch } = useSnapshot()
  const { openNewSession, openBatchCreate } = useAppDialogs()
  const { resolvedTheme, setTheme } = useTheme()
  const [mergeOpen, setMergeOpen] = useState(false)
  const [helpOpen, setHelpOpen] = useState(false)
  const askedRef = useRef(false)

  useEffect(() => {
    if (askedRef.current) return
    askedRef.current = true
    void requestNotificationPermission()
  }, [])

  const worktrees = data?.worktrees ?? []
  const selected = name ?? worktrees[0]?.name ?? null

  // Notify when a running agent finishes.
  useEffect(() => {
    for (const item of worktrees) {
      const before = previousStatus.get(item.id)
      if (before === 'running' && item.agent_status !== 'running') {
        notifyDesktop(
          `${item.name} finished`,
          item.last_result ?? 'The agent exited.',
        )
      }
      previousStatus.set(item.id, item.agent_status)
    }
  }, [worktrees])

  function move(delta: number) {
    if (!worktrees.length) return
    const index = worktrees.findIndex((item) => item.name === selected)
    const next = Math.min(
      worktrees.length - 1,
      Math.max(0, (index === -1 ? 0 : index) + delta),
    )
    navigate(`/worktrees/${encodeURIComponent(worktrees[next].name)}`)
  }

  function merge() {
    if (!selected) {
      toast.error('Select a worktree first')
      return
    }
    setMergeOpen(true)
  }

  useKeyboardShortcuts({
    onRefresh: () => void refetch(),
    onRefreshPr: () => {
      void refetch().then(() => toast.success('Snapshot refreshed'))
    },
    onHelp: () => setHelpOpen(true),
    onMove: move,
    onOpenDetails: () => {
      if (selected) navigate(`/worktrees/${encodeURIComponent(selected)}`)
    },
    onMerge: merge,
  })

  if (isLoading) {
    return (
      <div className="space-y-6">
        <div className="space-y-2">
          <Skeleton className="h-8 w-48" />
          <Skeleton className="h-4 w-72" />
        </div>
        <div className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4">
          {Array.from({ length: 4 }).map((_, index) => (
            <Skeleton key={index} className="h-28 w-full" />
          ))}
        </div>
        <Skeleton className="h-96 w-full" />
      </div>
    )
  }

  if (error) {
    return <SnapshotError error={error} onRetry={() => void refetch()} />
  }

  if (!data) return null

  const selectedWorktree =
    worktrees.find((worktree) => worktree.name === selected) ?? null

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">Worktrees</h1>
          <InfoTooltip content="Each session is an isolated Git worktree, so agents never collide.">
            <p className="text-sm text-muted-foreground">
              Many agents. One repo. Zero collisions.
            </p>
          </InfoTooltip>
        </div>
        <div className="flex items-center gap-2">
          <InfoTooltip content="Managed sessions in this repository.">
            <p className="font-mono text-xs text-muted-foreground">
              {worktrees.length} session{worktrees.length === 1 ? '' : 's'}
            </p>
          </InfoTooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button variant="outline" size="sm" onClick={openBatchCreate}>
                <Layers className="h-4 w-4" />
                Batch
              </Button>
            </TooltipTrigger>
            <TooltipContent>Create multiple sessions at once.</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button size="sm" onClick={openNewSession}>
                <Plus className="h-4 w-4" />
                New
              </Button>
            </TooltipTrigger>
            <TooltipContent>Create a new session.</TooltipContent>
          </Tooltip>
        </div>
      </div>

      <SummaryCards snapshot={data} />

      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_440px]">
        <WorktreeList
          worktrees={worktrees}
          selected={selected}
          onSelect={(next) =>
            navigate(`/worktrees/${encodeURIComponent(next)}`)
          }
        />
        <div className="xl:sticky xl:top-20 xl:self-start">
          <WorktreeDetails
            worktree={selectedWorktree}
            mergeOpen={mergeOpen}
            onMergeOpenChange={setMergeOpen}
          />
        </div>
      </div>

      <Dialog open={helpOpen} onOpenChange={setHelpOpen}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <Keyboard className="h-4 w-4 text-primary" />
              Keyboard shortcuts
            </DialogTitle>
            <DialogDescription>
              Press <kbd>?</kbd> any time to reopen this list.
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
            {[
              ['n', 'New session'],
              ['b', 'Batch create'],
              ['r', 'Refresh'],
              ['p', 'Refresh PR'],
              ['j / k', 'Move selection'],
              ['Enter', 'Open details'],
              ['m', 'Merge'],
              ['Ctrl K', 'Command palette'],
              ['g w', 'Worktrees'],
              ['g d', 'Doctor'],
            ].map(([keys, label]) => (
              <div key={keys} className="flex items-center justify-between">
                <span className="text-muted-foreground">{label}</span>
                <kbd className="rounded border bg-muted px-1.5 py-0.5 font-mono text-xs">
                  {keys}
                </kbd>
              </div>
            ))}
          </div>
          <div className="flex items-center justify-between rounded-lg border p-3">
            <span className="text-sm">Theme</span>
            <Button
              variant="outline"
              size="sm"
              onClick={() =>
                setTheme(resolvedTheme === 'dark' ? 'light' : 'dark')
              }
              title="Switch between light and dark themes."
            >
              {resolvedTheme === 'dark' ? (
                <Sun className="h-4 w-4" />
              ) : (
                <Moon className="h-4 w-4" />
              )}
              {resolvedTheme === 'dark' ? 'Light' : 'Dark'}
            </Button>
          </div>
          <Button
            variant="ghost"
            size="sm"
            className="justify-start"
            onClick={() => void refetch()}
            title="Reload the snapshot now."
          >
            <RefreshCw className="h-4 w-4" />
            Refresh now
          </Button>
        </DialogContent>
      </Dialog>
    </div>
  )
}