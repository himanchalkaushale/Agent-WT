import {
  useMutation,
  useQuery,
  useQueryClient,
  type UseMutationOptions,
} from '@tanstack/react-query'

import { api } from './client'
import type {
  ActionResult,
  BatchStartRequest,
  BatchStartResult,
  Snapshot,
} from './types'

export function useSnapshot() {
  return useQuery({
    queryKey: ['snapshot'],
    queryFn: api.snapshot,
    refetchInterval: (query) => {
      const data = query.state.data as Snapshot | undefined
      const running = data?.worktrees.some(
        (worktree) => worktree.agent_status === 'running',
      )
      return running ? 2000 : 10000
    },
  })
}

export function usePr() {
  return useQuery({
    queryKey: ['pr'],
    queryFn: api.pr,
    staleTime: 30_000,
  })
}

export function useLogs(name: string | null, lines = 200) {
  return useQuery({
    queryKey: ['logs', name, lines],
    queryFn: () => api.logs(name as string, lines),
    enabled: Boolean(name),
    refetchInterval: 2000,
  })
}

export function useDiff(name: string | null) {
  return useQuery({
    queryKey: ['diff', name],
    queryFn: () => api.diff(name as string),
    enabled: Boolean(name),
    staleTime: 5_000,
  })
}

export function useBatchStartMutation(
  options?: Omit<
    UseMutationOptions<BatchStartResult, Error, BatchStartRequest>,
    'mutationFn'
  >,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn: (body: BatchStartRequest) => api.batchStart(body),
    ...options,
    onSuccess: (data, variables, onMutateResult, context) => {
      void queryClient.invalidateQueries({ queryKey: ['snapshot'] })
      options?.onSuccess?.(data, variables, onMutateResult, context)
    },
  })
}

export function useActionMutation<TVariables, TResult extends ActionResult = ActionResult>(
  mutationFn: (variables: TVariables) => Promise<TResult>,
  options?: Omit<
    UseMutationOptions<TResult, Error, TVariables>,
    'mutationFn'
  >,
) {
  const queryClient = useQueryClient()
  return useMutation({
    mutationFn,
    ...options,
    onSuccess: (data, variables, onMutateResult, context) => {
      void queryClient.invalidateQueries({ queryKey: ['snapshot'] })
      options?.onSuccess?.(data, variables, onMutateResult, context)
    },
  })
}
