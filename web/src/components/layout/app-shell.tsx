import { useState } from 'react'
import { Outlet, useLocation } from 'react-router-dom'

import { AppDialogsProvider } from '@/components/app-dialogs'
import { CommandPalette } from '@/components/common/command-palette'
import { TopBar } from '@/components/layout/top-bar'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { useGsap } from '@/hooks/use-gsap'
import { fadeInUp } from '@/lib/gsap'

function PageTransition() {
  const location = useLocation()
  const ref = useGsap<HTMLDivElement>(
    (scope) => {
      fadeInUp(scope, { y: 6 })
    },
    [location.pathname],
  )

  return (
    <div ref={ref}>
      <Outlet />
    </div>
  )
}

export function AppShell() {
  const [paletteOpen, setPaletteOpen] = useState(false)

  return (
    <TooltipProvider delayDuration={200}>
      <AppDialogsProvider>
        <div className="flex min-h-screen flex-col bg-background">
          <TopBar onOpenCommandPalette={() => setPaletteOpen(true)} />
          <main className="flex-1 p-4 lg:p-6">
            <PageTransition />
          </main>
        </div>
        <CommandPalette open={paletteOpen} onOpenChange={setPaletteOpen} />
        <Toaster richColors closeButton />
      </AppDialogsProvider>
    </TooltipProvider>
  )
}