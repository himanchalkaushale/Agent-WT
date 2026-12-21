import { memo, useState } from 'react'
import { useTheme } from 'next-themes'
import {
  ChevronDown,
  ChevronRight,
  FileCode2,
  FileDiff,
} from 'lucide-react'
import {
  Highlight,
  Prism,
  themes,
  type PrismTheme,
} from 'prism-react-renderer'

import type { DiffLine, ParsedDiffFile, SplitRow } from '@/lib/diff'
import { languageForPath, pairHunkLines } from '@/lib/diff'
import { cn } from '@/lib/utils'

interface DiffViewerProps {
  files: ParsedDiffFile[]
  mode: 'unified' | 'split'
  wrap: boolean
  /** Prefix for file anchors so compact and full-screen views do not collide. */
  idPrefix?: string
  className?: string
}

export function DiffViewer({
  files,
  mode,
  wrap,
  idPrefix = 'diff',
  className,
}: DiffViewerProps) {
  const { resolvedTheme } = useTheme()
  const theme = resolvedTheme === 'dark' ? themes.vsDark : themes.github
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set())

  function toggle(path: string) {
    setCollapsed((current) => {
      const next = new Set(current)
      if (next.has(path)) next.delete(path)
      else next.add(path)
      return next
    })
  }

  if (!files.length) {
    return (
      <div
        className={cn(
          'flex h-full min-h-[200px] flex-col items-center justify-center gap-1 p-6 text-center',
          className,
        )}
      >
        <FileDiff className="h-5 w-5 text-muted-foreground" />
        <p className="text-sm font-medium">No changes</p>
        <p className="max-w-xs text-xs text-muted-foreground">
          This worktree matches its base exactly.
        </p>
      </div>
    )
  }

  return (
    <div className={cn('divide-y', className)}>
      {files.map((file, index) => {
        const isCollapsed = collapsed.has(file.path)
        const language = languageForPath(file.path)
        return (
          <section
            key={`${file.path}-${index}`}
            id={`${idPrefix}-file-${index}`}
            className="scroll-mt-14"
          >
            <button
              type="button"
              onClick={() => toggle(file.path)}
              aria-expanded={!isCollapsed}
              title={isCollapsed ? 'Expand this file' : 'Collapse this file'}
              className="sticky top-0 z-10 flex w-full items-center gap-2 border-b bg-muted/80 px-3 py-2 text-left backdrop-blur supports-[backdrop-filter]:bg-muted/60"
            >
              {isCollapsed ? (
                <ChevronRight className="h-4 w-4 shrink-0 text-muted-foreground" />
              ) : (
                <ChevronDown className="h-4 w-4 shrink-0 text-muted-foreground" />
              )}
              <FileCode2 className="h-4 w-4 shrink-0 text-muted-foreground" />
              <span className="min-w-0 truncate font-mono text-xs font-medium">
                {file.path}
              </span>
              <FileStatusBadge status={file.status} />
              <span className="ml-auto flex shrink-0 items-center gap-2 font-mono text-xs">
                <span className="text-emerald-600 dark:text-emerald-400">
                  +{file.added}
                </span>
                <span className="text-red-600 dark:text-red-400">
                  -{file.removed}
                </span>
              </span>
            </button>

            {!isCollapsed ? (
              file.binary ? (
                <div className="px-4 py-6 text-center text-xs text-muted-foreground">
                  Binary file not shown.
                </div>
              ) : file.hunks.length === 0 ? (
                <div className="px-4 py-6 text-center text-xs text-muted-foreground">
                  No textual changes.
                </div>
              ) : (
                <div
                  className={cn(
                    'overflow-x-auto',
                    wrap && 'overflow-x-hidden',
                  )}
                >
                  {file.hunks.map((hunk, hunkIndex) => (
                    <div key={`${hunk.header}-${hunkIndex}`}>
                      <div className="border-y bg-muted/40 px-3 py-1 font-mono text-[11px] text-muted-foreground">
                        {hunk.header}
                      </div>
                      {mode === 'unified'
                        ? hunk.lines.map((line, lineIndex) => (
                            <UnifiedLine
                              key={lineIndex}
                              line={line}
                              language={language}
                              theme={theme}
                              wrap={wrap}
                            />
                          ))
                        : pairHunkLines(hunk.lines).map((row, rowIndex) => (
                            <SplitLine
                              key={rowIndex}
                              row={row}
                              language={language}
                              theme={theme}
                              wrap={wrap}
                            />
                          ))}
                    </div>
                  ))}
                </div>
              )
            ) : null}
          </section>
        )
      })}
    </div>
  )
}

function FileStatusBadge({ status }: { status: ParsedDiffFile['status'] }) {
  if (status === 'modified') return null
  const label =
    status === 'added'
      ? 'Added'
      : status === 'deleted'
        ? 'Deleted'
        : status === 'renamed'
          ? 'Renamed'
          : 'Binary'
  return (
    <span
      title={
        status === 'added'
          ? 'New file'
          : status === 'deleted'
            ? 'Deleted file'
            : status === 'renamed'
              ? 'Renamed file'
              : 'Binary file'
      }
      className={cn(
        'shrink-0 rounded border px-1.5 py-0.5 text-[10px] font-medium uppercase tracking-wide',
        status === 'added' &&
          'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300',
        status === 'deleted' &&
          'border-red-500/30 bg-red-500/10 text-red-700 dark:text-red-300',
        status === 'renamed' &&
          'border-sky-500/30 bg-sky-500/10 text-sky-700 dark:text-sky-300',
        status === 'binary' &&
          'border-border bg-muted text-muted-foreground',
      )}
    >
      {label}
    </span>
  )
}

const CodeLine = memo(function CodeLine({
  content,
  language,
  theme,
}: {
  content: string
  language: string
  theme: PrismTheme
}) {
  return (
    <Highlight
      prism={Prism}
      theme={theme}
      code={content || ' '}
      language={language}
    >
      {({ tokens, getTokenProps }) => (
        <span>
          {tokens[0]?.map((token, index) => (
            <span key={index} {...getTokenProps({ token })} />
          ))}
        </span>
      )}
    </Highlight>
  )
})

const UnifiedLine = memo(function UnifiedLine({
  line,
  language,
  theme,
  wrap,
}: {
  line: DiffLine
  language: string
  theme: PrismTheme
  wrap: boolean
}) {
  if (line.kind === 'meta') {
    return (
      <div className="px-3 py-0.5 font-mono text-[11px] text-muted-foreground">
        {line.content}
      </div>
    )
  }
  const isAdd = line.kind === 'add'
  const isDel = line.kind === 'del'
  return (
    <div
      className={cn(
        'flex min-w-0 font-mono text-xs leading-5',
        isAdd && 'bg-emerald-500/10 dark:bg-emerald-500/15',
        isDel && 'bg-red-500/10 dark:bg-red-500/15',
      )}
    >
      <span className="w-12 shrink-0 select-none border-r px-2 text-right text-muted-foreground/70">
        {line.oldNumber ?? ''}
      </span>
      <span className="w-12 shrink-0 select-none border-r px-2 text-right text-muted-foreground/70">
        {line.newNumber ?? ''}
      </span>
      <span
        className={cn(
          'w-5 shrink-0 select-none text-center',
          isAdd && 'text-emerald-600 dark:text-emerald-400',
          isDel && 'text-red-600 dark:text-red-400',
        )}
      >
        {isAdd ? '+' : isDel ? '-' : ' '}
      </span>
      <span
        className={cn(
          'min-w-0 flex-1 px-2',
          wrap ? 'whitespace-pre-wrap break-words' : 'whitespace-pre',
        )}
      >
        <CodeLine content={line.content} language={language} theme={theme} />
      </span>
    </div>
  )
})

const SplitLine = memo(function SplitLine({
  row,
  language,
  theme,
  wrap,
}: {
  row: SplitRow
  language: string
  theme: PrismTheme
  wrap: boolean
}) {
  if (row.left?.kind === 'meta') {
    return (
      <div className="px-3 py-0.5 font-mono text-[11px] text-muted-foreground">
        {row.left.content}
      </div>
    )
  }
  return (
    <div className="grid grid-cols-2 divide-x">
      <SplitCell
        line={row.left}
        side="left"
        language={language}
        theme={theme}
        wrap={wrap}
      />
      <SplitCell
        line={row.right}
        side="right"
        language={language}
        theme={theme}
        wrap={wrap}
      />
    </div>
  )
})

function SplitCell({
  line,
  side,
  language,
  theme,
  wrap,
}: {
  line: DiffLine | null
  side: 'left' | 'right'
  language: string
  theme: PrismTheme
  wrap: boolean
}) {
  if (!line) {
    return (
      <div className="flex min-w-0 bg-muted/20 font-mono text-xs leading-5">
        <span className="w-12 shrink-0 select-none border-r px-2 text-right text-muted-foreground/40">
          {' '}
        </span>
        <span className="min-w-0 flex-1 px-2">{' '}</span>
      </div>
    )
  }
  const isAdd = line.kind === 'add'
  const isDel = line.kind === 'del'
  const number = side === 'left' ? line.oldNumber : line.newNumber
  const prefix = side === 'left' ? (isDel ? '-' : ' ') : isAdd ? '+' : ' '
  return (
    <div
      className={cn(
        'flex min-w-0 font-mono text-xs leading-5',
        isAdd && 'bg-emerald-500/10 dark:bg-emerald-500/15',
        isDel && 'bg-red-500/10 dark:bg-red-500/15',
      )}
    >
      <span className="w-12 shrink-0 select-none border-r px-2 text-right text-muted-foreground/70">
        {number ?? ''}
      </span>
      <span
        className={cn(
          'w-5 shrink-0 select-none text-center',
          isAdd && 'text-emerald-600 dark:text-emerald-400',
          isDel && 'text-red-600 dark:text-red-400',
        )}
      >
        {prefix}
      </span>
      <span
        className={cn(
          'min-w-0 flex-1 px-2',
          wrap ? 'whitespace-pre-wrap break-words' : 'whitespace-pre',
        )}
      >
        <CodeLine content={line.content} language={language} theme={theme} />
      </span>
    </div>
  )
}
