import {
  createContext,
  useContext,
  useMemo,
  useState,
  type ReactNode,
} from 'react'

import { BatchCreateDialog } from '@/components/sessions/batch-create-dialog'
import { NewSessionDialog } from '@/components/sessions/new-session-dialog'

interface AppDialogsValue {
  openNewSession: () => void
  openBatchCreate: () => void
}

const AppDialogsContext = createContext<AppDialogsValue | null>(null)

export function AppDialogsProvider({ children }: { children: ReactNode }) {
  const [newSessionOpen, setNewSessionOpen] = useState(false)
  const [batchOpen, setBatchOpen] = useState(false)

  const value = useMemo<AppDialogsValue>(
    () => ({
      openNewSession: () => setNewSessionOpen(true),
      openBatchCreate: () => setBatchOpen(true),
    }),
    [],
  )

  return (
    <AppDialogsContext.Provider value={value}>
      {children}
      <NewSessionDialog
        open={newSessionOpen}
        onOpenChange={setNewSessionOpen}
      />
      <BatchCreateDialog open={batchOpen} onOpenChange={setBatchOpen} />
    </AppDialogsContext.Provider>
  )
}

export function useAppDialogs() {
  const context = useContext(AppDialogsContext)
  if (!context) {
    throw new Error('useAppDialogs must be used within AppDialogsProvider')
  }
  return context
}