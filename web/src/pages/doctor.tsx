import { CheckCircle2, TriangleAlert, XCircle } from 'lucide-react'

import { useSnapshot } from '@/api/queries'
import { InfoTooltip } from '@/components/common/info-tooltip'
import { SnapshotError } from '@/components/common/snapshot-error'
import { Badge } from '@/components/ui/badge'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card'
import { Skeleton } from '@/components/ui/skeleton'
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from '@/components/ui/table'

export function DoctorPage() {
  const { data, isLoading, error, refetch } = useSnapshot()

  if (isLoading) {
    return (
      <div className="space-y-4">
        <Skeleton className="h-8 w-40" />
        <Skeleton className="h-64 w-full" />
      </div>
    )
  }

  if (error) {
    return <SnapshotError error={error} onRetry={() => void refetch()} />
  }

  if (!data) return null

  const doctor = data.doctor
  const available = data.agents.filter((agent) => agent.available).length

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-semibold tracking-tight">Doctor</h1>
        <p className="text-sm text-muted-foreground">
          Environment, agent, and repository diagnostics.
        </p>
      </div>

      <div className="grid gap-4 md:grid-cols-3">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              <InfoTooltip content="Absolute path to the repository root.">
                Repository
              </InfoTooltip>
            </CardTitle>
          </CardHeader>
          <CardContent className="font-mono text-sm">
            {doctor.repository}
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              <InfoTooltip content="Terminal adapter agentwt will use to launch agents.">
                Terminal
              </InfoTooltip>
            </CardTitle>
          </CardHeader>
          <CardContent className="font-mono text-sm">
            {doctor.terminal ?? 'not detected'}
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-xs font-semibold uppercase tracking-wide text-muted-foreground">
              <InfoTooltip content="Agent adapter chosen by auto-detection.">
                Selected agent
              </InfoTooltip>
            </CardTitle>
          </CardHeader>
          <CardContent className="font-mono text-sm">
            {doctor.selected_agent ?? 'none'}
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <XCircle className="h-4 w-4 text-destructive" />
              <InfoTooltip content="Problems that block or break agentwt in this repository.">
                Issues
              </InfoTooltip>
            </CardTitle>
          </CardHeader>
          <CardContent>
            {doctor.issues.length ? (
              <ul className="space-y-2 text-sm">
                {doctor.issues.map((issue) => (
                  <li key={issue} className="flex gap-2">
                    <span className="mt-1 h-1.5 w-1.5 shrink-0 rounded-full bg-destructive" />
                    {issue}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="flex items-center gap-2 text-sm text-muted-foreground">
                <CheckCircle2 className="h-4 w-4 text-success" />
                No issues found.
              </p>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <TriangleAlert className="h-4 w-4 text-warning" />
              <InfoTooltip content="Non-fatal configuration or environment warnings.">
                Warnings
              </InfoTooltip>
            </CardTitle>
          </CardHeader>
          <CardContent>
            {doctor.warnings.length ? (
              <ul className="space-y-2 text-sm">
                {doctor.warnings.map((warning) => (
                  <li key={warning} className="flex gap-2">
                    <span className="mt-1 h-1.5 w-1.5 shrink-0 rounded-full bg-warning" />
                    {warning}
                  </li>
                ))}
              </ul>
            ) : (
              <p className="text-sm text-muted-foreground">No warnings.</p>
            )}
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Agent adapters</CardTitle>
          <InfoTooltip content="Lower priority numbers win when multiple agents are installed.">
            <p className="text-sm text-muted-foreground">
              {available} of {data.agents.length} found on this machine.
              Auto-detection picks the lowest priority number.
            </p>
          </InfoTooltip>
        </CardHeader>
        <CardContent className="p-0">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>
                  <InfoTooltip content="Agent adapter name.">Name</InfoTooltip>
                </TableHead>
                <TableHead>
                  <InfoTooltip content="Executable configured for this adapter.">
                    Executable
                  </InfoTooltip>
                </TableHead>
                <TableHead className="hidden md:table-cell">
                  <InfoTooltip content="Absolute path resolved from PATH.">
                    Resolved
                  </InfoTooltip>
                </TableHead>
                <TableHead>
                  <InfoTooltip content="Lower numbers are preferred during auto-detection.">
                    Priority
                  </InfoTooltip>
                </TableHead>
                <TableHead className="hidden lg:table-cell">
                  <InfoTooltip content="Alternative names accepted by this adapter.">
                    Aliases
                  </InfoTooltip>
                </TableHead>
                <TableHead>
                  <InfoTooltip content="Whether the executable was found on this machine.">
                    Status
                  </InfoTooltip>
                </TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.agents.map((agent) => (
                <TableRow key={agent.name}>
                  <TableCell className="font-medium">{agent.name}</TableCell>
                  <TableCell className="font-mono text-xs">
                    {agent.executable}
                  </TableCell>
                  <TableCell className="hidden max-w-[280px] truncate font-mono text-xs text-muted-foreground md:table-cell">
                    {agent.resolved ?? '—'}
                  </TableCell>
                  <TableCell className="tabular-nums">
                    {agent.priority}
                  </TableCell>
                  <TableCell className="hidden text-xs text-muted-foreground lg:table-cell">
                    {agent.aliases.length ? agent.aliases.join(', ') : '—'}
                  </TableCell>
                  <TableCell>
                    {agent.available ? (
                      <InfoTooltip
                        content="This adapter's executable was found on PATH."
                        className="inline-flex hover:no-underline"
                      >
                        <Badge variant="success">found</Badge>
                      </InfoTooltip>
                    ) : (
                      <InfoTooltip
                        content="This adapter's executable was not found on PATH."
                        className="inline-flex hover:no-underline"
                      >
                        <Badge variant="muted">missing</Badge>
                      </InfoTooltip>
                    )}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  )
}