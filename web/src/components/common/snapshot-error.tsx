import { useState } from 'react'

import { AuthError } from '@/api/client'
import { EmptyState } from '@/components/common/empty-state'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'

interface SnapshotErrorProps {
  error: Error
  onRetry?: () => void
}

const TOKEN_KEY = 'agentwt-token'

/**
 * Explain why the dashboard has no data and what actually fixes it.
 *
 * The one failure users hit in practice is a stale token: `agentwt serve`
 * mints a new token on every start, while the browser keeps the previous one
 * in sessionStorage. Reloading does not help, because the stale token is
 * cached — so the fix is to supply the current one. It is printed by the
 * server and recoverable with `agentwt serve --status`, so the field below
 * takes it directly instead of sending the user in circles.
 */
export function SnapshotError({ error, onRetry }: SnapshotErrorProps) {
  const [value, setValue] = useState('')

  if (error instanceof AuthError) {
    const submit = () => {
      const token = value.trim()
      if (!token) return
      // The URL parameter wins over sessionStorage, so a stale `?token=` in the
      // address bar would shadow the token just pasted. Drop it first.
      const url = new URL(window.location.href)
      if (url.searchParams.has('token')) {
        url.searchParams.delete('token')
        window.history.replaceState({}, '', url)
      }
      sessionStorage.setItem(TOKEN_KEY, token)
      window.location.reload()
    }

    return (
      <EmptyState
        title="The access token is missing or out of date"
        description="agentwt generates a new access token every time `agentwt serve` starts, and this tab has an older one. Run `agentwt serve --status` to print the current URL, or paste the token from the terminal that started the server."
        action={
          <div className="flex w-full max-w-md flex-col items-center gap-3">
            <form
              className="flex w-full items-center gap-2"
              onSubmit={(event) => {
                event.preventDefault()
                submit()
              }}
            >
              <Input
                aria-label="Access token"
                autoComplete="off"
                placeholder="Paste access token"
                title="Paste the token printed by agentwt serve."
                value={value}
                onChange={(event) => setValue(event.target.value)}
              />
              <Button
                type="submit"
                size="sm"
                disabled={!value.trim()}
                title="Store this token and reload the dashboard."
              >
                Use token
              </Button>
            </form>
            {onRetry ? (
              <Button
                size="sm"
                variant="ghost"
                onClick={onRetry}
                title="Try loading the snapshot again."
              >
                Retry
              </Button>
            ) : null}
          </div>
        }
      />
    )
  }

  return (
    <EmptyState
      title="Could not load the snapshot"
      description={error.message}
      action={
        onRetry ? (
          <Button
            size="sm"
            variant="outline"
            onClick={onRetry}
            title="Try loading the snapshot again."
          >
            Retry
          </Button>
        ) : undefined
      }
    />
  )
}