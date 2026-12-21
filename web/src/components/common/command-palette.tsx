import { useEffect } from 'react'
import { useNavigate } from 'react-router-dom'
import { useQueryClient } from '@tanstack/react-query'
import { useTheme } from 'next-themes'
import {
  GitBranch,
  Layers,
  Moon,
  Plus,
  RefreshCw,
  Stethoscope,
  Sun,
} from 'lucide-react'

import { useAppDialogs } from '@/components/app-dialogs'
import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
  CommandShortcut,
} from '@/components/ui/command'

interface CommandPaletteProps {
  open: boolean
  onOpenChange: (open: boolean) => void
}

export function CommandPalette({ open, onOpenChange }: CommandPaletteProps) {
  const navigate = useNavigate()
  const queryClient = useQueryClient()
  const { resolvedTheme, setTheme } = useTheme()
  const { openNewSession, openBatchCreate } = useAppDialogs()

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault()
        onOpenChange(!open)
      }
    }
    window.addEventListener('keydown', onKeyDown)
    return () => window.removeEventListener('keydown', onKeyDown)
  }, [open, onOpenChange])

  function run(action: () => void) {
    onOpenChange(false)
    action()
  }

  return (
    <CommandDialog open={open} onOpenChange={onOpenChange}>
      <CommandInput placeholder="Type a command or search…" />
      <CommandList>
        <CommandEmpty>No results found.</CommandEmpty>
        <CommandGroup heading="Actions">
          <CommandItem
            onSelect={() => run(openNewSession)}
            value="new session create"
          >
            <Plus className="h-4 w-4" />
            New session
            <CommandShortcut>n</CommandShortcut>
          </CommandItem>
          <CommandItem
            onSelect={() => run(openBatchCreate)}
            value="batch create multiple sessions"
          >
            <Layers className="h-4 w-4" />
            Batch create
            <CommandShortcut>b</CommandShortcut>
          </CommandItem>
          <CommandItem
            onSelect={() =>
              run(() => {
                void queryClient.invalidateQueries({ queryKey: ['snapshot'] })
              })
            }
            value="refresh reload"
          >
            <RefreshCw className="h-4 w-4" />
            Refresh
            <CommandShortcut>r</CommandShortcut>
          </CommandItem>
          <CommandItem
            onSelect={() =>
              run(() => setTheme(resolvedTheme === 'dark' ? 'light' : 'dark'))
            }
            value="theme dark light toggle"
          >
            {resolvedTheme === 'dark' ? (
              <Sun className="h-4 w-4" />
            ) : (
              <Moon className="h-4 w-4" />
            )}
            Toggle theme
          </CommandItem>
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Navigate">
          <CommandItem
            onSelect={() => run(() => navigate('/worktrees'))}
            value="worktrees"
          >
            <GitBranch className="h-4 w-4" />
            Worktrees
            <CommandShortcut>g w</CommandShortcut>
          </CommandItem>
          <CommandItem
            onSelect={() => run(() => navigate('/doctor'))}
            value="doctor diagnostics"
          >
            <Stethoscope className="h-4 w-4" />
            Doctor
            <CommandShortcut>g d</CommandShortcut>
          </CommandItem>
        </CommandGroup>
      </CommandList>
    </CommandDialog>
  )
}
