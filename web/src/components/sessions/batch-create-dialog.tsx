import { useMemo, useState } from 'react'
import { CheckCircle2, Layers, Loader2, XCircle } from 'lucide-react'
import { toast } from 'sonner'

import { useBatchStartMutation, useSnapshot } from '@/api/queries'
import type { BatchStartResult } from '@/api/types'
import { InfoTooltip } from '@/components/common/info-tooltip'
import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Skeleton } from '@/components/ui/skeleton'
import { Textarea } from '@/components/ui/textarea'

interface BatchCreateDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

interface ParsedLine {
  name: string
  prompt: string
  valid: boolean
}

const NAME_PATTERN = /^[a-zA-Z0-9][a-zA-Z0-9._-]*$/

function parse(text: string): ParsedLine[] {
  return text
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const index = line.indexOf(':')
      const name = (index === -1 ? line : line.slice(0, index)).trim()
      const prompt = index === -1 ? '' : line.slice(index + 1).trim()
      return { name, prompt, valid: NAME_PATTERN.test(name) }
    })
}

export function BatchCreateDialog({
  open,
  onOpenChange,
}: BatchCreateDialogProps) {
  const { data: snapshot } = useSnapshot()
  const [text, setText] = useState('')
  const [agent, setAgent] = useState('auto')
  const [base, setBase] = useState('')
  const [noLaunch, setNoLaunch] = useState(false)
  const [result, setResult] = useState<BatchStartResult | null>(null)

  const parsed = useMemo(() => parse(text), [text])
  const invalid = parsed.filter((item) => !item.valid)
  const duplicateNames = useMemo(() => {
    const seen = new Set<string>()
    const dupes = new Set<string>()
    for (const item of parsed) {
      if (seen.has(item.name)) dupes.add(item.name)
      seen.add(item.name)
    }
    return [...dupes]
  }, [parsed])

  const mutation = useBatchStartMutation({
    onSuccess: (data) => {
      setResult(data)
      const ok = data.results.filter((item) => item.ok).length
      if (ok === data.results.length) {
        toast.success(`Created ${ok} session${ok === 1 ? '' : 's'}`)
      } else {
        toast.warning(`Created ${ok} of ${data.results.length} sessions`)
      }
    },
    onError: (error) =>
      toast.error('Batch create failed', { description: error.message }),
  })

  const agents = snapshot?.agents.filter((item) => item.available) ?? []
  const canSubmit =
    parsed.length > 0 &&
    invalid.length === 0 &&
    duplicateNames.length === 0 &&
    !mutation.isPending

  function submit() {
    mutation.mutate({
      sessions: parsed.map((item) => ({
        name: item.name,
        agent: agent === 'auto' ? undefined : agent,
        base: base.trim() || undefined,
        no_launch: noLaunch,
        prompt: item.prompt || undefined,
      })),
    })
  }

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          setText('')
          setResult(null)
          mutation.reset()
        }
        onOpenChange(next)
      }}
    >
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Layers className="h-4 w-4 text-primary" />
            Batch create sessions
          </DialogTitle>
          <DialogDescription>
            One session per line as <code>name: prompt</code>. Each line creates
            an isolated worktree and launches an agent.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-2">
            <Label htmlFor="batch-text">
              <InfoTooltip content="One session per line as name: prompt. Each line creates an isolated worktree.">
                Sessions
              </InfoTooltip>
            </Label>
            <Textarea
              id="batch-text"
              value={text}
              onChange={(event) => setText(event.target.value)}
              rows={7}
              className="font-mono text-xs"
              placeholder={
                'hero: build the hero section with a headline and CTA\nabout: build the about page\npricing: build the pricing table'
              }
            />
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="batch-agent">
                <InfoTooltip content="Agent adapter to launch for every session. Auto picks the installed adapter with the lowest priority.">
                  Agent
                </InfoTooltip>
              </Label>
              <Select value={agent} onValueChange={setAgent}>
                <SelectTrigger id="batch-agent">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="auto">auto (detect)</SelectItem>
                  {agents.map((item) => (
                    <SelectItem key={item.name} value={item.name}>
                      {item.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="space-y-2">
              <Label htmlFor="batch-base">
                <InfoTooltip content="Branch or commit every session starts from. Defaults to the repository's current branch.">
                  Base branch
                </InfoTooltip>
              </Label>
              <input
                id="batch-base"
                value={base}
                onChange={(event) => setBase(event.target.value)}
                placeholder={snapshot?.repo.base_branch ?? 'main'}
                className="flex h-9 w-full rounded-md border border-input bg-transparent px-3 py-1 text-sm shadow-sm placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
              />
            </div>
          </div>

          {parsed.length ? (
            <div className="rounded-lg border">
              <div className="max-h-48 overflow-auto">
                <table className="w-full text-xs">
                  <thead className="sticky top-0 bg-muted/80 backdrop-blur">
                    <tr>
                      <th className="px-3 py-2 text-left font-medium">Name</th>
                      <th className="px-3 py-2 text-left font-medium">Prompt</th>
                    </tr>
                  </thead>
                  <tbody>
                    {parsed.map((item, index) => (
                      <tr key={`${item.name}-${index}`} className="border-t">
                        <td className="px-3 py-1.5 font-mono">
                          {item.valid ? (
                            item.name
                          ) : (
                            <span className="text-destructive">
                              {item.name || '(empty)'}
                            </span>
                          )}
                        </td>
                        <td className="max-w-[380px] truncate px-3 py-1.5 text-muted-foreground">
                          {item.prompt || '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </div>
          ) : null}

          {invalid.length ? (
            <p className="text-xs text-destructive">
              Invalid name{invalid.length === 1 ? '' : 's'}:{' '}
              {invalid.map((item) => item.name || '(empty)').join(', ')}
            </p>
          ) : null}
          {duplicateNames.length ? (
            <p className="text-xs text-destructive">
              Duplicate name{duplicateNames.length === 1 ? '' : 's'}:{' '}
              {duplicateNames.join(', ')}
            </p>
          ) : null}

          <label className="flex items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={noLaunch}
              onChange={(event) => setNoLaunch(event.target.checked)}
              className="h-4 w-4 rounded border-input"
            />
            Create the worktrees without launching agents
          </label>

          {mutation.isPending ? (
            <Skeleton className="h-10 w-full" />
          ) : result ? (
            <div className="space-y-1 rounded-lg border p-3">
              {result.results.map((item) => (
                <div key={item.name} className="flex items-start gap-2 text-xs">
                  {item.ok ? (
                    <CheckCircle2 className="mt-0.5 h-3.5 w-3.5 shrink-0 text-success" />
                  ) : (
                    <XCircle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-destructive" />
                  )}
                  <span className="font-mono">{item.name}</span>
                  <span className="min-w-0 flex-1 truncate text-muted-foreground">
                    {item.ok
                      ? 'created'
                      : item.stderr || item.stdout || 'failed'}
                  </span>
                </div>
              ))}
            </div>
          ) : null}
        </div>

        <DialogFooter>
          <Button
            variant="outline"
            onClick={() => onOpenChange(false)}
            title="Close without creating sessions."
          >
            Close
          </Button>
          <Button
            disabled={!canSubmit}
            onClick={submit}
            title="Create every valid session in the list."
          >
            {mutation.isPending ? (
              <Loader2 className="h-4 w-4 animate-spin" />
            ) : (
              <Layers className="h-4 w-4" />
            )}
            Create {parsed.length || ''} session{parsed.length === 1 ? '' : 's'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}