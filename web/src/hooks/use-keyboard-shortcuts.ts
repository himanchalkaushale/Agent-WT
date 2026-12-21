import { useEffect } from 'react'
import { useNavigate } from 'react-router-dom'

import { useAppDialogs } from '@/components/app-dialogs'

function isEditable(target: EventTarget | null) {
  if (!(target instanceof HTMLElement)) return false
  const tag = target.tagName.toLowerCase()
  return (
    tag === 'input' ||
    tag === 'textarea' ||
    tag === 'select' ||
    target.isContentEditable
  )
}

interface ShortcutsOptions {
  onRefresh: () => void
  onRefreshPr: () => void
  onHelp: () => void
  onMove: (delta: number) => void
  onOpenDetails: () => void
  onMerge: () => void
}

export function useKeyboardShortcuts({
  onRefresh,
  onRefreshPr,
  onHelp,
  onMove,
  onOpenDetails,
  onMerge,
}: ShortcutsOptions) {
  const navigate = useNavigate()
  const { openNewSession, openBatchCreate } = useAppDialogs()

  useEffect(() => {
    let pendingG = false
    let gTimer: number | undefined

    function onKeyDown(event: KeyboardEvent) {
      if (isEditable(event.target)) return
      if (event.metaKey || event.ctrlKey || event.altKey) return

      if (pendingG) {
        pendingG = false
        window.clearTimeout(gTimer)
        switch (event.key.toLowerCase()) {
          case 'w':
            navigate('/worktrees')
            return
          case 'd':
            navigate('/doctor')
            return
        }
      }

      switch (event.key) {
        case 'n':
          event.preventDefault()
          openNewSession()
          break
        case 'b':
          event.preventDefault()
          openBatchCreate()
          break
        case 'r':
          event.preventDefault()
          onRefresh()
          break
        case 'p':
          event.preventDefault()
          onRefreshPr()
          break
        case 'j':
        case 'ArrowDown':
          event.preventDefault()
          onMove(1)
          break
        case 'k':
        case 'ArrowUp':
          event.preventDefault()
          onMove(-1)
          break
        case 'Enter':
          onOpenDetails()
          break
        case 'm':
          event.preventDefault()
          onMerge()
          break
        case '?':
          event.preventDefault()
          onHelp()
          break
        case 'g':
          pendingG = true
          gTimer = window.setTimeout(() => {
            pendingG = false
          }, 800)
          break
        default:
          break
      }
    }

    window.addEventListener('keydown', onKeyDown)
    return () => {
      window.removeEventListener('keydown', onKeyDown)
      window.clearTimeout(gTimer)
    }
  }, [
    navigate,
    onRefresh,
    onRefreshPr,
    onHelp,
    onMove,
    onOpenDetails,
    onMerge,
    openNewSession,
    openBatchCreate,
  ])
}