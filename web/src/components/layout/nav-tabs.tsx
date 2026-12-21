import { NavLink } from 'react-router-dom'
import { GitBranch, Stethoscope } from 'lucide-react'

import type { Snapshot } from '@/api/types'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'

/** The dashboard's top-level views. This is the only place they are listed. */
export const NAV_ITEMS = [
  { to: '/worktrees', label: 'Worktrees', icon: GitBranch, shortcut: 'g w' },
  { to: '/doctor', label: 'Doctor', icon: Stethoscope, shortcut: 'g d' },
] as const

interface NavTabsProps {
  snapshot?: Snapshot
}

/**
 * Primary navigation, rendered as text links in the top bar.
 *
 * This replaced a collapsible side panel: two destinations did not justify the
 * horizontal space, and the panel duplicated what the command palette offers.
 */
export function NavTabs({ snapshot }: NavTabsProps) {
  const managed = snapshot?.worktrees.filter((worktree) => worktree.managed) ?? []
  const sessionCount = managed.length
  const running = managed.filter(
    (worktree) => worktree.agent_status === 'running',
  ).length
  const issues = snapshot?.doctor.issues.length ?? 0
  const warnings = snapshot?.doctor.warnings.length ?? 0

  return (
    <nav className="flex items-center gap-1" aria-label="Primary">
      {NAV_ITEMS.map((item) => {
        const Icon = item.icon
        const isWorktrees = item.to === '/worktrees'
        const isDoctor = item.to === '/doctor'
        const doctorTone =
          issues > 0 ? 'destructive' : warnings > 0 ? 'warning' : null
        return (
          <Tooltip key={item.to}>
            <TooltipTrigger asChild>
              <span className="inline-flex">
                <NavLink
                  to={item.to}
                  title={`${item.label} (${item.shortcut})`}
                  className={({ isActive }) =>
                    cn(
                      'flex items-center gap-2 rounded-md px-3 py-1.5 text-sm font-medium transition-colors',
                      isActive
                        ? 'bg-primary/10 text-primary shadow-sm ring-1 ring-primary/20'
                        : 'text-muted-foreground hover:bg-accent hover:text-accent-foreground',
                    )
                  }
                >
                  <Icon className="h-4 w-4 shrink-0" />
                  <span className="hidden sm:inline">{item.label}</span>
                  {isWorktrees && sessionCount > 0 ? (
                    <span className="rounded-full bg-muted px-1.5 py-0.5 text-[10px] font-medium text-foreground/70">
                      {sessionCount}
                    </span>
                  ) : null}
                  {isDoctor && doctorTone ? (
                    <span
                      className={cn(
                        'h-1.5 w-1.5 rounded-full',
                        doctorTone === 'destructive'
                          ? 'bg-destructive'
                          : 'bg-warning',
                      )}
                      aria-label={
                        issues > 0
                          ? `${issues} doctor issue${issues === 1 ? '' : 's'}`
                          : `${warnings} doctor warning${warnings === 1 ? '' : 's'}`
                      }
                    />
                  ) : null}
                  {isWorktrees && running > 0 ? (
                    <span
                      className="hidden items-center gap-1 rounded-full bg-emerald-500/10 px-1.5 py-0.5 text-[10px] font-medium text-emerald-600 dark:text-emerald-400 md:inline-flex"
                      title={`${running} running agent${running === 1 ? '' : 's'}`}
                    >
                      <span className="h-1.5 w-1.5 animate-pulse rounded-full bg-emerald-500" />
                      {running}
                    </span>
                  ) : null}
                </NavLink>
              </span>
            </TooltipTrigger>
            <TooltipContent>
              <div className="flex flex-col gap-0.5">
                <span className="font-medium">{item.label}</span>
                <span className="text-xs text-muted-foreground">
                  Shortcut: {item.shortcut}
                </span>
                {isWorktrees && sessionCount > 0 ? (
                  <span className="text-xs">
                    {sessionCount} managed session
                    {sessionCount === 1 ? '' : 's'}
                  </span>
                ) : null}
                {isWorktrees && running > 0 ? (
                  <span className="text-xs text-emerald-500">
                    {running} running
                  </span>
                ) : null}
                {isDoctor && issues > 0 ? (
                  <span className="text-xs text-destructive">
                    {issues} issue{issues === 1 ? '' : 's'}
                  </span>
                ) : null}
                {isDoctor && issues === 0 && warnings > 0 ? (
                  <span className="text-xs text-warning">
                    {warnings} warning{warnings === 1 ? '' : 's'}
                  </span>
                ) : null}
              </div>
            </TooltipContent>
          </Tooltip>
        )
      })}
    </nav>
  )
}
