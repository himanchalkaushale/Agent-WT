import type { ReactNode } from 'react'

import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from '@/components/ui/tooltip'
import { cn } from '@/lib/utils'

interface InfoTooltipProps {
  children: ReactNode
  content: ReactNode
  side?: 'top' | 'right' | 'bottom' | 'left'
  className?: string
  /** Use `div` when wrapping block content such as a card. */
  as?: 'span' | 'div'
}

/**
 * Hover/focus hint for non-button content such as labels, badges, and table
 * headers. Buttons should use the Tooltip primitives directly so the trigger
 * stays keyboard-focusable.
 */
export function InfoTooltip({
  children,
  content,
  side = 'top',
  className,
  as: Comp = 'span',
}: InfoTooltipProps) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Comp
          className={cn(
            'cursor-help decoration-dotted underline-offset-4 hover:underline',
            className,
          )}
        >
          {children}
        </Comp>
      </TooltipTrigger>
      <TooltipContent side={side}>{content}</TooltipContent>
    </Tooltip>
  )
}
