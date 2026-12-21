import { useNavigate } from 'react-router-dom'
import {
  ChevronDown,
  Copy,
  GitBranch,
  Layers,
  Plus,
  RefreshCw,
  Search,
  Stethoscope,
} from 'lucide-react'
import { toast } from 'sonner'

import { useSnapshot } from '@/api/queries'
import { useAppDialogs } from '@/components/app-dialogs'
import { ThemeToggle } from '@/components/common/theme-toggle'
import { Wordmark } from '@/components/common/wordmark'
import { NavTabs } from '@/components/layout/nav-tabs'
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
import { formatRelativeTime } from '@/lib/format'
import { cn } from '@/lib/utils'

interface TopBarProps {
  onOpenCommandPalette: () => void
}

export function TopBar({ onOpenCommandPalette }: TopBarProps) {
  const { data: snapshot, isFetching, refetch } = useSnapshot()
  const { openNewSession, openBatchCreate } = useAppDialogs()
  const navigate = useNavigate()

  const repo = snapshot?.repo
  const baseBranch = repo?.base_branch
  const managed =
    snapshot?.worktrees.filter((worktree) => worktree.managed) ?? []
  const running = managed.filter(
    (worktree) => worktree.agent_status === 'running',
  ).length
  const dirty = managed.filter((worktree) => worktree.clean === false).length
  const shortcut =
    typeof navigator !== 'undefined' &&
    /Mac|iPhone|iPad/.test(navigator.platform)
      ? '⌘K'
      : 'Ctrl K'

  function refresh() {
    void refetch()
  }

  async function copy(value: string, message: string) {
    try {
      await navigator.clipboard.writeText(value)
      toast.success(message)
    } catch {
      toast.error('Could not copy to clipboard')
    }
  }

  return (
    <header className="sticky top-0 z-30 border-b bg-background/80 backdrop-blur supports-[backdrop-filter]:bg-background/60">
      {isFetching ? (
        <div className="absolute inset-x-0 top-0 h-0.5 overflow-hidden bg-primary/20">
          <div className="h-full w-1/3 animate-progress-indeterminate bg-primary" />
        </div>
      ) : null}

      <div className="grid h-14 grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-3 px-4">
        <div className="flex min-w-0 items-center gap-3">
          <Wordmark className="shrink-0 text-lg sm:text-xl" />

          {repo ? (
            <div className="hidden min-w-0 items-center gap-2 sm:flex">
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <button
                    type="button"
                    className="flex min-w-0 items-center gap-2 rounded-md px-2 py-1 text-left transition-colors hover:bg-accent"
                    title={repo.root}
                    aria-label={`Repository ${repo.name}`}
                  >
                    <span className="truncate text-sm font-semibold">
                      {repo.name}
                    </span>
                    {baseBranch ? (
                      <span className="hidden items-center gap-1 rounded-md bg-muted px-2 py-0.5 font-mono text-xs text-foreground/70 md:inline-flex">
                        <GitBranch className="h-3 w-3" />
                        {baseBranch}
                      </span>
                    ) : null}
                    <ChevronDown className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                  </button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="start" className="w-72">
                  <DropdownMenuLabel className="font-normal">
                    <div className="flex flex-col gap-0.5">
                      <span className="text-sm font-semibold">{repo.name}</span>
                      <span className="truncate font-mono text-[11px] text-muted-foreground">
                        {repo.root}
                      </span>
                    </div>
                  </DropdownMenuLabel>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem
                    onClick={() =>
                      void copy(repo.root, 'Repository path copied')
                    }
                  >
                    <Copy className="h-4 w-4" />
                    Copy repository path
                  </DropdownMenuItem>
                  {baseBranch ? (
                    <DropdownMenuItem
                      onClick={() =>
                        void copy(baseBranch, 'Branch name copied')
                      }
                    >
                      <GitBranch className="h-4 w-4" />
                      Copy branch name
                    </DropdownMenuItem>
                  ) : null}
                  <DropdownMenuSeparator />
                  <DropdownMenuItem onClick={refresh}>
                    <RefreshCw
                      className={cn('h-4 w-4', isFetching && 'animate-spin')}
                    />
                    Refresh snapshot
                  </DropdownMenuItem>
                  <DropdownMenuItem onClick={() => navigate('/doctor')}>
                    <Stethoscope className="h-4 w-4" />
                    Open doctor
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>

              {running > 0 ? (
                <span
                  className="hidden items-center gap-1 rounded-full bg-emerald-500/10 px-2 py-0.5 text-[10px] font-medium text-emerald-600 dark:text-emerald-400 md:inline-flex"
                  title={`${running} running agent${running === 1 ? '' : 's'}`}
                >
                  <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-500" />
                  {running}
                </span>
              ) : null}
              {dirty > 0 ? (
                <span
                  className="hidden items-center gap-1 rounded-full bg-amber-500/10 px-2 py-0.5 text-[10px] font-medium text-amber-600 dark:text-amber-400 md:inline-flex"
                  title={`${dirty} dirty worktree${dirty === 1 ? '' : 's'}`}
                >
                  <span className="h-1.5 w-1.5 rounded-full bg-amber-500" />
                  {dirty}
                </span>
              ) : null}
            </div>
          ) : null}
        </div>

        <NavTabs snapshot={snapshot} />

        <div className="flex items-center justify-end gap-1">
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                onClick={onOpenCommandPalette}
                className="hidden h-9 w-56 items-center gap-2 rounded-md border bg-muted/30 px-3 text-sm text-muted-foreground transition-colors hover:bg-accent hover:text-accent-foreground md:flex"
                aria-label="Search sessions and commands"
              >
                <Search className="h-4 w-4" />
                <span className="flex-1 text-left">Search…</span>
                <kbd className="rounded border bg-background px-1.5 py-0.5 font-mono text-[10px]">
                  {shortcut}
                </kbd>
              </button>
            </TooltipTrigger>
            <TooltipContent>
              Search sessions and commands{' '}
              <kbd className="ml-1">{shortcut}</kbd>
            </TooltipContent>
          </Tooltip>

          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                className="md:hidden"
                aria-label="Search"
                onClick={onOpenCommandPalette}
              >
                <Search className="h-4 w-4" />
              </Button>
            </TooltipTrigger>
            <TooltipContent>
              Search <kbd className="ml-1">{shortcut}</kbd>
            </TooltipContent>
          </Tooltip>

          <ThemeToggle />

          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                className="hidden sm:inline-flex"
                aria-label="Refresh snapshot"
                onClick={refresh}
              >
                <RefreshCw
                  className={cn('h-4 w-4', isFetching && 'animate-spin')}
                />
              </Button>
            </TooltipTrigger>
            <TooltipContent>
              <div className="flex flex-col gap-0.5">
                <span>Refresh snapshot</span>
                <span className="text-xs text-muted-foreground">
                  Updated {formatRelativeTime(snapshot?.generated_at)}
                </span>
              </div>
            </TooltipContent>
          </Tooltip>

          <div className="flex items-center">
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  size="sm"
                  className="rounded-r-none"
                  onClick={openNewSession}
                >
                  <Plus className="h-4 w-4" />
                  <span className="hidden sm:inline">New session</span>
                </Button>
              </TooltipTrigger>
              <TooltipContent>Create a new session.</TooltipContent>
            </Tooltip>
            <DropdownMenu>
              <DropdownMenuTrigger asChild>
                <Button
                  size="sm"
                  className="rounded-l-none border-l border-primary-foreground/20 px-2 shadow-none"
                  aria-label="More session actions"
                  title="More session actions"
                >
                  <ChevronDown className="h-4 w-4" />
                </Button>
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                <DropdownMenuItem onClick={openNewSession}>
                  <Plus className="h-4 w-4" />
                  New session
                </DropdownMenuItem>
                <DropdownMenuItem onClick={openBatchCreate}>
                  <Layers className="h-4 w-4" />
                  Batch create
                </DropdownMenuItem>
              </DropdownMenuContent>
            </DropdownMenu>
          </div>
        </div>
      </div>
    </header>
  )
}
