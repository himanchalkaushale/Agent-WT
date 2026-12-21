import { useMemo, useState } from 'react'
import {
  Columns2,
  FileDiff,
  Maximize2,
  RefreshCw,
  Rows3,
  WrapText,
  X,
} from 'lucide-react'

import { useDiff } from '@/api/queries'
import { DiffViewer } from '@/components/details/diff-viewer'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogTitle,
} from '@/components/ui/dialog'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import type { ParsedDiffFile } from '@/lib/diff'
import { parsePatch } from '@/lib/diff'
import { cn } from '@/lib/utils'

interface DiffTabProps {
  name: string
}

type DiffMode = 'unified' | 'split'

export function DiffTab({ name }: DiffTabProps) {
  const { data, isLoading, error, isFetching, refetch } = useDiff(name)
  const [selected, setSelected] = useState<string | null>(null)
  const [mode, setMode] = useState<DiffMode>('unified')
  const [wrap, setWrap] = useState(false)
  const [fullScreen, setFullScreen] = useState(false)

  const parsedFiles = useMemo(() => {
    const parsed = parsePatch(data?.patch ?? '')
    const known = new Set(parsed.map((file) => file.path))
    const missing = (data?.files ?? [])
      .filter((file) => !known.has(file.path))
      .map<ParsedDiffFile>((file) => ({
        oldPath: file.path,
        newPath: file.path,
        path: file.path,
        status: file.untracked ? 'added' : 'binary',
        added: file.added,
        removed: file.removed,
        binary: true,
        hunks: [],
      }))
    return [...parsed, ...missing]
  }, [data?.patch, data?.files])
  const visibleFiles = useMemo(() => {
    if (!selected) return parsedFiles
    const match = parsedFiles.filter(
      (file) => file.path === selected || file.oldPath === selected,
    )
    return match.length ? match : parsedFiles
  }, [parsedFiles, selected])
  const totalAdded = parsedFiles.reduce((sum, file) => sum + file.added, 0)
  const totalRemoved = parsedFiles.reduce((sum, file) => sum + file.removed, 0)

  if (isLoading) return <Skeleton className="h-64 w-full" />

  if (error) {
    return (
      <div className="flex flex-col items-center gap-3 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
        <p>{error.message}</p>
        <Button variant="outline" size="sm" onClick={() => void refetch()}>
          <RefreshCw className="h-4 w-4" />
          Retry
        </Button>
      </div>
    )
  }

  const files = data?.files ?? []

  if (!files.length) {
    return (
      <div className="flex h-full min-h-[240px] flex-col items-center justify-center gap-2 rounded-lg border border-dashed p-6 text-center">
        <FileDiff className="h-6 w-6 text-muted-foreground" />
        <p className="text-sm font-medium">No changes</p>
        <p className="max-w-xs text-xs text-muted-foreground">
          This worktree matches {data?.base ?? 'its base'} exactly.
        </p>
        <Button variant="outline" size="sm" onClick={() => void refetch()}>
          <RefreshCw className={cn('h-4 w-4', isFetching && 'animate-spin')} />
          Refresh
        </Button>
      </div>
    )
  }

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
          <span>
            {files.length} changed file{files.length === 1 ? '' : 's'} against{' '}
            <span className="font-mono">{data?.base}</span>
          </span>
          <span className="font-mono text-emerald-600 dark:text-emerald-400">
            +{totalAdded}
          </span>
          <span className="font-mono text-red-600 dark:text-red-400">
            -{totalRemoved}
          </span>
        </div>
        <DiffToolbar
          compact
          mode={mode}
          onModeChange={setMode}
          wrap={wrap}
          onWrapChange={setWrap}
          onRefresh={() => void refetch()}
          isFetching={isFetching}
          onFullScreen={() => setFullScreen(true)}
        />
      </div>

      <div className="flex flex-wrap gap-1">
        <button
          type="button"
          onClick={() => setSelected(null)}
          title="Show every changed file."
          className={cn(
            'rounded-md border px-2 py-1 text-xs transition-colors',
            selected === null
              ? 'border-primary bg-primary/10 text-primary'
              : 'text-muted-foreground hover:bg-accent',
          )}
        >
          All files
        </button>
        {files.map((file) => (
          <button
            key={file.path}
            type="button"
            onClick={() => setSelected(file.path)}
            title={`Show only ${file.path}`}
            className={cn(
              'flex items-center gap-2 rounded-md border px-2 py-1 font-mono text-xs transition-colors',
              selected === file.path
                ? 'border-primary bg-primary/10 text-primary'
                : 'text-muted-foreground hover:bg-accent',
            )}
          >
            <span className="max-w-[220px] truncate">{file.path}</span>
            <Badge variant="success" className="px-1 py-0 text-[10px]">
              +{file.added}
            </Badge>
            <Badge variant="destructive" className="px-1 py-0 text-[10px]">
              -{file.removed}
            </Badge>
          </button>
        ))}
      </div>

      <div className="h-[420px] overflow-auto rounded-lg border bg-background">
        <DiffViewer
          files={visibleFiles}
          mode={mode}
          wrap={wrap}
          idPrefix="compact"
        />
      </div>

      <Dialog open={fullScreen} onOpenChange={setFullScreen}>
        <DialogContent className="flex h-[calc(100vh-1rem)] w-[calc(100vw-1rem)] max-w-none flex-col gap-0 overflow-hidden p-0 sm:rounded-xl [&>button]:hidden">
          <div className="flex items-center justify-between gap-3 border-b px-4 py-3">
            <div className="min-w-0">
              <DialogTitle className="truncate text-base">Diff</DialogTitle>
              <DialogDescription className="truncate text-xs text-muted-foreground">
                {files.length} changed file{files.length === 1 ? '' : 's'}{' '}
                against <span className="font-mono">{data?.base}</span>
              </DialogDescription>
            </div>
            <div className="flex shrink-0 items-center gap-2">
              <span className="hidden items-center gap-2 font-mono text-xs sm:flex">
                <span className="text-emerald-600 dark:text-emerald-400">
                  +{totalAdded}
                </span>
                <span className="text-red-600 dark:text-red-400">
                  -{totalRemoved}
                </span>
              </span>
              <DiffToolbar
                mode={mode}
                onModeChange={setMode}
                wrap={wrap}
                onWrapChange={setWrap}
                onRefresh={() => void refetch()}
                isFetching={isFetching}
                onClose={() => setFullScreen(false)}
              />
            </div>
          </div>

          <div className="flex min-h-0 flex-1">
            <aside className="hidden w-72 shrink-0 overflow-y-auto border-r bg-muted/20 lg:block">
              <div className="sticky top-0 border-b bg-background/80 px-3 py-2 text-xs font-medium text-muted-foreground backdrop-blur">
                Files
              </div>
              <div className="p-2">
                {parsedFiles.map((file, index) => (
                  <button
                    key={`${file.path}-${index}`}
                    type="button"
                    onClick={() => scrollToFile(index)}
                    title={`Jump to ${file.path}`}
                    className="flex w-full items-center gap-2 rounded-md px-2 py-1.5 text-left text-xs hover:bg-accent"
                  >
                    <FileStatusDot status={file.status} />
                    <span className="min-w-0 flex-1 truncate font-mono">
                      {file.path}
                    </span>
                    <span className="shrink-0 font-mono text-[10px] text-emerald-600 dark:text-emerald-400">
                      +{file.added}
                    </span>
                    <span className="shrink-0 font-mono text-[10px] text-red-600 dark:text-red-400">
                      -{file.removed}
                    </span>
                  </button>
                ))}
              </div>
            </aside>

            <div className="min-w-0 flex-1 overflow-auto">
              <DiffViewer
                files={parsedFiles}
                mode={mode}
                wrap={wrap}
                idPrefix="full"
              />
            </div>
          </div>
        </DialogContent>
      </Dialog>
    </div>
  )
}

function scrollToFile(index: number) {
  document
    .getElementById(`full-file-${index}`)
    ?.scrollIntoView({ behavior: 'smooth', block: 'start' })
}

function FileStatusDot({ status }: { status: ParsedDiffFile['status'] }) {
  return (
    <span
      title={
        status === 'added'
          ? 'Added file'
          : status === 'deleted'
            ? 'Deleted file'
            : status === 'renamed'
              ? 'Renamed file'
              : status === 'binary'
                ? 'Binary file'
                : 'Modified file'
      }
      className={cn(
        'h-2 w-2 shrink-0 rounded-full',
        status === 'added' && 'bg-emerald-500',
        status === 'deleted' && 'bg-red-500',
        status === 'renamed' && 'bg-sky-500',
        status === 'binary' && 'bg-muted-foreground',
        status === 'modified' && 'bg-amber-500',
      )}
    />
  )
}

function DiffToolbar({
  compact = false,
  mode,
  onModeChange,
  wrap,
  onWrapChange,
  onRefresh,
  isFetching,
  onFullScreen,
  onClose,
}: {
  compact?: boolean
  mode: DiffMode
  onModeChange: (mode: DiffMode) => void
  wrap: boolean
  onWrapChange: (wrap: boolean) => void
  onRefresh: () => void
  isFetching: boolean
  onFullScreen?: () => void
  onClose?: () => void
}) {
  const size = compact ? 'icon' : 'sm'
  return (
    <div className="flex items-center gap-1">
      <ToolbarButton
        size={size}
        label="Unified diff"
        active={mode === 'unified'}
        onClick={() => onModeChange('unified')}
      >
        <Rows3 className="h-4 w-4" />
        {!compact ? <span className="hidden sm:inline">Unified</span> : null}
      </ToolbarButton>
      <ToolbarButton
        size={size}
        label="Split diff"
        active={mode === 'split'}
        onClick={() => onModeChange('split')}
      >
        <Columns2 className="h-4 w-4" />
        {!compact ? <span className="hidden sm:inline">Split</span> : null}
      </ToolbarButton>
      <ToolbarButton
        size={size}
        label="Toggle word wrap"
        active={wrap}
        onClick={() => onWrapChange(!wrap)}
      >
        <WrapText className="h-4 w-4" />
        {!compact ? <span className="hidden sm:inline">Wrap</span> : null}
      </ToolbarButton>
      <ToolbarButton
        size={size}
        label="Refresh diff"
        onClick={onRefresh}
      >
        <RefreshCw className={cn('h-4 w-4', isFetching && 'animate-spin')} />
      </ToolbarButton>
      {onFullScreen ? (
        <ToolbarButton
          size={size}
          label="Open full-screen diff"
          onClick={onFullScreen}
        >
          <Maximize2 className="h-4 w-4" />
        </ToolbarButton>
      ) : null}
      {onClose ? (
        <ToolbarButton
          size={size}
          label="Close full-screen diff"
          onClick={onClose}
        >
          <X className="h-4 w-4" />
        </ToolbarButton>
      ) : null}
    </div>
  )
}

function ToolbarButton({
  size,
  label,
  active = false,
  onClick,
  children,
}: {
  size: 'icon' | 'sm'
  label: string
  active?: boolean
  onClick: () => void
  children: React.ReactNode
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          variant={active ? 'secondary' : 'ghost'}
          size={size}
          onClick={onClick}
          aria-label={label}
        >
          {children}
        </Button>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  )
}
