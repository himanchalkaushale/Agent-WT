import { createBrowserRouter, Navigate } from 'react-router-dom'

import { AppShell } from '@/components/layout/app-shell'
import { DoctorPage } from '@/pages/doctor'
import { WorktreesPage } from '@/pages/worktrees'

export const router = createBrowserRouter([
  {
    path: '/',
    element: <AppShell />,
    children: [
      { index: true, element: <Navigate to="/worktrees" replace /> },
      { path: 'worktrees', element: <WorktreesPage /> },
      { path: 'worktrees/:name', element: <WorktreesPage /> },
      { path: 'doctor', element: <DoctorPage /> },
      { path: '*', element: <Navigate to="/worktrees" replace /> },
    ],
  },
])
