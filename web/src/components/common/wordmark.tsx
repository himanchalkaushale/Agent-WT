import { cn } from '@/lib/utils'

interface WordmarkProps {
  className?: string
  /** Renders a compact monogram instead of the full name. */
  collapsed?: boolean
}

/**
 * Typographic wordmark. The name carries the brand; no image assets.
 */
export function Wordmark({ className, collapsed = false }: WordmarkProps) {
  if (collapsed) {
    return (
      <span
        className={cn(
          'select-none font-semibold leading-none tracking-tight',
          className,
        )}
        aria-label="agentwt"
        title="agentwt — safe Git worktrees for coding agents"
      >
        a<span className="text-primary">w</span>
      </span>
    )
  }

  return (
    <span
      className={cn(
        'select-none font-semibold leading-none tracking-tight',
        className,
      )}
      title="agentwt — safe Git worktrees for coding agents"
    >
      agent<span className="text-primary">wt</span>
    </span>
  )
}