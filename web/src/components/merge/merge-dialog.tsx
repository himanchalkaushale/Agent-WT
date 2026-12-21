import { useMemo, useState } from 'react'
import {
  AlertTriangle,
  CheckCircle2,
  GitMerge,
  Loader2,
  Upload,
  XCircle,
} from 'lucide-react'
import { toast } from 'sonner'

import { api } from '@/api/client'
import { useActionMutation, useSnapshot } from '@/api/queries'
import type { MergePreview, WorktreeInfo } from '@/api/types'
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
import { Separator } from '@/components/ui/separator'
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'

interface MergeDialogProps {
  worktree: WorktreeInfo | null
  open: boolean
  onOpenChange: (open: boolean) => void
}

export function MergeDialog({ worktree, open, onOpenChange }: MergeDialogProps) {
  const { data: snapshot } = useSnapshot()
  const [target, setTarget] = useState('')
  const [preview, setPreview] = useState<MergePreview | null>(null)
  const [previewing, setPreviewing] = useState(false)
  const [merged, setMerged] = useState(false)

  const targets = useMemo(() => {
    const branches = new Set<string>()
    const base = snapshot?.repo.base_branch
    if (base) branches.add(base)
    for (const item of snapshot?.worktrees ?? []) {
      if (item.branch) branches.add(item.branch)
    }
    if (worktree?.base) branches.add(worktree.base)
    return [...branches].filter((branch) => branch !== worktree?.branch)
  }, [snapshot, worktree])

  const agentRunning = worktree?.agent_status === 'running'
  const targetDirty = snapshot?.worktrees.find(
    (item) => item.branch === target,
  )?.clean === false

  const mergeMutation = useActionMutation(api.merge, {
    onSuccess: (result) => {
      if (result.ok) {
        setMerged(true)
        toast.success('Merged locally', {
          description: 'Nothing was pushed. Push when you are ready.',
        })
      } else {
        toast.error('Merge failed', {
          description: result.stderr || result.stdout || undefined,
        })
      }
    },
    onError: (error) =>
      toast.error('Merge failed', { description: error.message }),
  })

  const pushMutation = useActionMutation(api.push, {
    onSuccess: (result) => {
      if (result.ok) {
        toast.success('Pushed', { description: result.stdout || undefined })
      } else {
        toast.error('Push failed', {
          description: result.stderr || result.stdout || undefined,
        })
      }
    },
    onError: (error) => toast.error('Push failed', { description: error.message }),
  })

  function reset() {
    setTarget('')
    setPreview(null)
    setMerged(false)
    mergeMutation.reset()
    pushMutation.reset()
  }

  async function runPreview() {
    if (!worktree || !target) return
    setPreviewing(true)
    setPreview(null)
    try {
      const result = await api.mergePreview({
        name: worktree.name,
        target,
      })
      setPreview(result)
    } catch (error) {
      toast.error('Preview failed', {
        description: error instanceof Error ? error.message : String(error),
      })
    } finally {
      setPreviewing(false)
    }
  }

  const blocked = agentRunning || targetDirty
  const canMerge = Boolean(preview?.clean) && !blocked && !merged

  return (
    <Dialog
      open={open}
      onOpenChange={(next) => {
        if (!next) reset()
        onOpenChange(next)
      }}
    >
      <DialogContent className="max-w-lg">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <GitMerge className="h-4 w-4 text-primary" />
            Merge {worktree?.name}
          </DialogTitle>
          <DialogDescription>
            Preview conflicts first. The merge is local only — pushing is a
            separate step.
          </DialogDescription>
        </DialogHeader>

        <div className="space-y-4">
          <div className="space-y-2">
            <Label htmlFor="merge-target">
              <InfoTooltip content="Target branch that will receive the merge. It must be checked out in a worktree.">
                Merge into
              </InfoTooltip>
            </Label>
            <Select
              value={target}
              onValueChange={(value) => {
                setTarget(value)
                setPreview(null)
                setMerged(false)
              }}
            >
              <SelectTrigger id="merge-target">
                <SelectValue placeholder="Choose a target branch" />
              </SelectTrigger>
              <SelectContent>
                {targets.map((branch) => (
                  <SelectItem key={branch} value={branch}>
                    {branch}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <p className="text-xs text-muted-foreground">
              The target branch must be checked out in a worktree.
            </p>
          </div>

          {blocked ? (
            <div className="flex items-start gap-2 rounded-lg border border-warning/40 bg-warning/10 p-3 text-sm">
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-warning" />
              <div className="space-y-0.5">
                {agentRunning ? (
                  <p>The agent is still running. Stop it before merging.</p>
                ) : null}
                {targetDirty ? (
                  <p>The target worktree has uncommitted changes.</p>
                ) : null}
              </div>
            </div>
          ) : null}

          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                variant="outline"
                className="w-full"
                disabled={!target || blocked || previewing}
                onClick={() => void runPreview()}
              >
                {previewing ? (
                  <Loader2 className="h-4 w-4 animate-spin" />
                ) : (
                  <GitMerge className="h-4 w-4" />
                )}
                Preview merge
              </Button>
            </TooltipTrigger>
            <TooltipContent>
              Check for conflicts without changing any working tree.
            </TooltipContent>
          </Tooltip>

          {preview ? (
            <div className="rounded-lg border p-3 text-sm">
              <div className="flex items-center gap-2 font-medium">
                {preview.clean ? (
                  <>
                    <CheckCircle2 className="h-4 w-4 text-success" />
                    Merges cleanly
                  </>
                ) : (
                  <>
                    <XCircle className="h-4 w-4 text-destructive" />
                    {preview.conflicts.length} conflict
                    {preview.conflicts.length === 1 ? '' : 's'}
                  </>
                )}
              </div>
              <p className="mt-1 font-mono text-xs text-muted-foreground">
                {preview.branch} → {preview.target}
              </p>
              {preview.conflicts.length ? (
                <ul className="mt-2 space-y-1 font-mono text-xs">
                  {preview.conflicts.map((file) => (
                    <li key={file} className="text-destructive">
                      {file}
                    </li>
                  ))}
                </ul>
              ) : null}
            </div>
          ) : null}

          {merged ? (
            <>
              <Separator />
              <div className="space-y-2">
                <p className="text-sm font-medium">
                  Merged into{' '}
                  <span className="font-mono text-xs">{preview?.target}</span>
                </p>
                <p className="text-xs text-muted-foreground">
                  Nothing was pushed. Push the target branch when you are ready.
                </p>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="secondary"
                      className="w-full"
                      disabled={pushMutation.isPending}
                      onClick={() =>
                        worktree &&
                        pushMutation.mutate({
                          name: worktree.name,
                          target: preview?.target ?? target,
                        })
                      }
                    >
                      {pushMutation.isPending ? (
                        <Loader2 className="h-4 w-4 animate-spin" />
                      ) : (
                        <Upload className="h-4 w-4" />
                      )}
                      Push {preview?.target ?? target}
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    Push the target branch to its remote.
                  </TooltipContent>
                </Tooltip>
              </div>
            </>
          ) : null}
        </div>

        <DialogFooter>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button variant="outline" onClick={() => onOpenChange(false)}>
                Close
              </Button>
            </TooltipTrigger>
            <TooltipContent>Close without merging.</TooltipContent>
          </Tooltip>
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                disabled={!canMerge || mergeMutation.isPending}
                onClick={() =>
                  worktree &&
                  mergeMutation.mutate({ name: worktree.name, target })
                }
              >
                {mergeMutation.isPending ? (
                  <Loader2 className="h-4 w-4 animate-spin" />
                ) : (
                  <GitMerge className="h-4 w-4" />
                )}
                Merge locally
              </Button>
            </TooltipTrigger>
            <TooltipContent>
              Merge the branch locally. Nothing is pushed.
            </TooltipContent>
          </Tooltip>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}