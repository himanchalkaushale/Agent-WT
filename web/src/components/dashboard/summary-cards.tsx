import { Bot, GitBranch, GitPullRequest, TriangleAlert } from 'lucide-react'

import type { Snapshot } from '@/api/types'
import { InfoTooltip } from '@/components/common/info-tooltip'
import { Card, CardContent } from '@/components/ui/card'
import { useGsap } from '@/hooks/use-gsap'
import { fadeInUp } from '@/lib/gsap'

export function SummaryCards({ snapshot }: { snapshot: Snapshot }) {
  const running = snapshot.worktrees.filter(
    (worktree) => worktree.agent_status === 'running',
  ).length
  const dirty = snapshot.worktrees.filter(
    (worktree) => worktree.clean === false,
  ).length
  const openPrs = snapshot.worktrees.filter(
    (worktree) => worktree.pr?.state.toLowerCase() === 'open',
  ).length
  const agents = snapshot.agents.filter((agent) => agent.available).length

  const cards = [
    {
      label: 'Running agents',
      value: running,
      hint: running ? 'working now' : 'all idle',
      description:
        'Sessions whose agent process is currently running. A running agent can be stopped from the session actions.',
      icon: Bot,
      tone: 'text-success',
    },
    {
      label: 'Dirty worktrees',
      value: dirty,
      hint: dirty ? 'need attention' : 'all clean',
      description:
        'Sessions with uncommitted changes. Cleanup refuses a dirty worktree unless you discard it.',
      icon: TriangleAlert,
      tone: dirty ? 'text-warning' : 'text-muted-foreground',
    },
    {
      label: 'Open PRs',
      value: openPrs,
      hint: openPrs ? 'ready for review' : 'none open',
      description:
        'Sessions whose branch has an open pull or merge request. Refresh PR status from the session actions.',
      icon: GitPullRequest,
      tone: 'text-primary',
    },
    {
      label: 'Agents found',
      value: agents,
      hint: `${snapshot.agents.length} configured`,
      description:
        'Agent adapters installed on this machine. Auto-detection picks the installed adapter with the lowest priority number.',
      icon: GitBranch,
      tone: 'text-muted-foreground',
    },
  ]

  const ref = useGsap<HTMLDivElement>(
    (scope) => {
      fadeInUp(scope.querySelectorAll('[data-card]'), { stagger: 0.05 })
    },
    [snapshot.generated_at],
  )

  return (
    <div
      ref={ref}
      className="grid gap-4 sm:grid-cols-2 xl:grid-cols-4"
    >
      {cards.map((card) => {
        const Icon = card.icon
        return (
          <InfoTooltip
            key={card.label}
            content={card.description}
            as="div"
            className="block hover:no-underline"
          >
            <Card data-card className="overflow-hidden">
              <CardContent className="flex items-start justify-between gap-3 p-5">
                <div className="space-y-1">
                  <p className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
                    {card.label}
                  </p>
                  <p className="text-2xl font-semibold tabular-nums">
                    {card.value}
                  </p>
                  <p className="text-[13px] text-muted-foreground">
                    {card.hint}
                  </p>
                </div>
                <div className="rounded-lg bg-muted p-2">
                  <Icon className={`h-4 w-4 ${card.tone}`} />
                </div>
              </CardContent>
            </Card>
          </InfoTooltip>
        )
      })}
    </div>
  )
}
