import { useLayoutEffect, useRef } from 'react'
import { gsap, prefersReducedMotion } from '@/lib/gsap'

export function useGsap<T extends HTMLElement = HTMLDivElement>(
  callback: (scope: T) => void,
  deps: unknown[] = [],
) {
  const ref = useRef<T>(null)

  useLayoutEffect(() => {
    if (!ref.current || prefersReducedMotion()) return
    const scope = ref.current
    const ctx = gsap.context(() => callback(scope), scope)
    return () => ctx.revert()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps)

  return ref
}
