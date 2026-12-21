import { useEffect, useState, type FormEvent } from 'react'
import { Loader2, Sparkles } from 'lucide-react'
import { toast } from 'sonner'

import { api } from '@/api/client'
import { useActionMutation, useSnapshot } from '@/api/queries'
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
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Textarea } from '@/components/ui/textarea'

interface NewSessionDialogProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

export function NewSessionDialog({
  open,
  onOpenChange,
}: NewSessionDialogProps) {
  const { data: snapshot } = useSnapshot()
  const [name, setName] = useState('')
  const [agent, setAgent] = useState('auto')
  const [base, setBase] = useState('')
  const [remote, setRemote] = useState('')
  const [noLaunch, setNoLaunch] = useState(false)
  const [prompt, setPrompt] = useState('')

  const mutation = useActionMutation(api.start, {
    onSuccess: (result) => {
      if (!result.ok) {
        toast.error('Session failed to start', {
          description: result.stderr || result.stdout || 'Unknown error',
        })
        return
      }
      toast.success(`Session “${name}” created`, {
        description: result.stdout || undefined,
      })
      onOpenChange(false)
    },
    onError: (error) => {
      toast.error('Session failed to start', { description: error.message })
    },
  })

  useEffect(() => {
    if (!open) return
    setName('')
    setAgent('auto')
    setBase('')
    setRemote('')
    setNoLaunch(false)
    setPrompt('')
    mutation.reset()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open])

  const agents = snapshot?.agents.filter((item) => item.available) ?? []
  const repo = snapshot?.repo

  function handleSubmit(event: FormEvent) {
    event.preventDefault()
    if (!name.trim()) return
    mutation.mutate({
      name: name.trim(),
      agent: agent === 'auto' ? undefined : agent,
      base: base.trim() || undefined,
      remote: remote.trim() || undefined,
      no_launch: noLaunch,
      prompt: prompt.trim() || undefined,
    })
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-w-xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Sparkles className="h-4 w-4 text-primary" />
            New session
          </DialogTitle>
          <DialogDescription>
            Create an isolated worktree and launch an agent. Nothing is
            committed, merged, or pushed automatically.
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={handleSubmit} className="space-y-4">
          <div className="space-y-2">
            <Label htmlFor="session-name">
              <InfoTooltip content="Used for the worktree directory and branch name.">
                Name
              </InfoTooltip>
            </Label>
            <Input
              id="session-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="hero-section"
              autoFocus
              required
            />
            <p className="text-xs text-muted-foreground">
              Used for the worktree directory and branch name.
            </p>
          </div>

          <div className="grid gap-4 sm:grid-cols-2">
            <div className="space-y-2">
              <Label htmlFor="session-agent">
                <InfoTooltip content="Agent adapter to launch. Auto picks the installed adapter with the lowest priority.">
                  Agent
                </InfoTooltip>
              </Label>
              <Select value={agent} onValueChange={setAgent}>
                <SelectTrigger id="session-agent">
                  <SelectValue placeholder="auto" />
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
              <Label htmlFor="session-base">
                <InfoTooltip content="Branch or commit to start from. Defaults to the repository's current branch.">
                  Base branch
                </InfoTooltip>
              </Label>
              <Input
                id="session-base"
                value={base}
                onChange={(event) => setBase(event.target.value)}
                placeholder={repo?.base_branch ?? 'main'}
              />
            </div>
          </div>

          <div className="space-y-2">
            <Label htmlFor="session-remote">
              <InfoTooltip content="Remote recorded for later sync and cleanup.">
                Remote
              </InfoTooltip>
            </Label>
            <Input
              id="session-remote"
              value={remote}
              onChange={(event) => setRemote(event.target.value)}
              placeholder={repo?.remote ?? 'origin'}
            />
          </div>

          <div className="space-y-2">
            <Label htmlFor="session-prompt">
              <InfoTooltip content="Optional first task passed to the agent after its configured arguments.">
                Initial prompt
              </InfoTooltip>
            </Label>
            <Textarea
              id="session-prompt"
              value={prompt}
              onChange={(event) => setPrompt(event.target.value)}
              placeholder="Describe the task for the agent. It is passed as the agent's first argument."
              rows={4}
            />
            <p className="text-xs text-muted-foreground">
              Optional. The prompt is passed to the agent after its configured
              arguments.
            </p>
          </div>

          <div className="flex items-center justify-between rounded-lg border p-3">
            <div className="space-y-0.5">
              <Label htmlFor="session-no-launch">
                <InfoTooltip content="Prepare the worktree only. You can launch the agent later.">
                  Create without launching
                </InfoTooltip>
              </Label>
              <p className="text-xs text-muted-foreground">
                Prepare the worktree only. You can launch the agent later.
              </p>
            </div>
            <Switch
              id="session-no-launch"
              checked={noLaunch}
              onCheckedChange={setNoLaunch}
            />
          </div>

          {mutation.error ? (
            <p className="rounded-md border border-destructive/40 bg-destructive/10 p-3 text-sm text-destructive">
              {mutation.error.message}
            </p>
          ) : null}

          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => onOpenChange(false)}
              title="Close without creating a session."
            >
              Cancel
            </Button>
            <Button
              type="submit"
              disabled={!name.trim() || mutation.isPending}
              title="Create the worktree and launch the selected agent."
            >
              {mutation.isPending ? (
                <Loader2 className="h-4 w-4 animate-spin" />
              ) : null}
              Create session
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
