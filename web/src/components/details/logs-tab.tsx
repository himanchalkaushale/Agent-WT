import { useEffect, useRef, useState } from 'react'
import { Download, RefreshCw, ScrollText } from 'lucide-react'
import { toast } from 'sonner'

import { useLogs } from '@/api/queries'
import { InfoTooltip } from '@/components/common/info-tooltip'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'

interface LogsTabProps {
  name: string
  running: boolean
}

export function LogsTab({ name, running }: LogsTabProps) {
  const { data, isLoading, error, isFetching, refetch } = useLogs(name, 200)
  const [autoScroll, setAutoScroll] = useState(true)
  const bottomRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    if (!autoScroll || !running) return
    bottomRef.current?.scrollIntoView({ block: 'end' })
  }, [data?.lines.length, autoScroll, running])

  function download() {
    if (!data?.lines.length) {
      toast.error('Nothing to download yet')
      return
    }
    const blob = new Blob([data.lines.join('\n')], { type: 'text/plain' })
    const url = URL.createObjectURL(blob)
    const anchor = document.createElement('a')
    anchor.href = url
    anchor.download = `${name}.log`
    anchor.click()
    URL.revokeObjectURL(url)
  }

  if (isLoading) {
    return <Skeleton className="h-64 w-full" />
  }

  if (error) {
    return (
      <div className="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
        {error.message}
      </div>
    )
  }

  const lines = data?.lines ?? []

  return (
    <div className="flex h-full flex-col gap-3">
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <ScrollText className="h-3.5 w-3.5" />
          <InfoTooltip
            content={
              data?.path
                ? `Supervisor log file: ${data.path}`
                : 'Supervisor log lines for this session.'
            }
          >
            <span>
              {lines.length} line{lines.length === 1 ? '' : 's'}
              {data?.truncated ? ' (truncated)' : ''}
            </span>
          </InfoTooltip>
          {running ? (
            <InfoTooltip content="The agent is running and new log lines may appear.">
              <span className="flex items-center gap-1 text-success">
                <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-success" />
                live
              </span>
            </InfoTooltip>
          ) : null}
        </div>
        <div className="flex items-center gap-1">
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label="Toggle auto-scroll"
                className={cn(autoScroll && 'text-primary')}
                onClick={() => setAutoScroll((value) => !value)}
              >
                <span className="text-[10px] font-semibold">⤓</span>
              </Button>
            </TooltipTrigger>
            <TooltipContent>
              {autoScroll
                ? 'Auto-scroll is on. Click to stop following new lines.'
                : 'Auto-scroll is off. Click to follow new lines.'}
            </TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label="Refresh logs"
                onClick={() => void refetch()}
              >
                <RefreshCw
                  className={cn('h-4 w-4', isFetching && 'animate-spin')}
                />
              </Button>
            </TooltipTrigger>
            <TooltipContent>Reload the latest supervisor log lines.</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="ghost"
                size="icon"
                aria-label="Download logs"
                onClick={download}
              >
                <Download className="h-4 w-4" />
              </Button>
            </TooltipTrigger>
            <TooltipContent>Download the visible log lines as a text file.</TooltipContent>
          </Tooltip>
        </div>
      </div>

      <ScrollArea className="h-[320px] rounded-lg border bg-muted/30">
        {lines.length ? (
          <pre className="p-3 font-mono text-xs leading-relaxed">
            {lines.map((line, index) => (
              <div key={index} className="whitespace-pre-wrap break-all">
                {line}
              </div>
            ))}
            <div ref={bottomRef} />
          </pre>
        ) : (
          <div className="flex h-full min-h-[200px] flex-col items-center justify-center gap-1 p-6 text-center">
            <ScrollText className="h-5 w-5 text-muted-foreground" />
            <p className="text-sm font-medium">No logs yet</p>
            <p className="max-w-xs text-xs text-muted-foreground">
              Supervisor logs appear once the agent has been launched through
              agentwt.
            </p>
          </div>
        )}
      </ScrollArea>
    </div>
  )
}