import { render, screen } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { ROUTES } from '@/lib/constants'
import { PROTECTED_ROUTES, router } from '@/router'

vi.mock('@/context/AuthContext', () => ({ useAuth: () => ({ isAuthenticated: true }) }))
vi.mock('@/components/layout/AppShell', () => ({ AppShell: () => null }))
vi.mock('@/components/RouteErrorBoundary', () => ({ RouteErrorBoundary: () => null }))
vi.mock('@/components/ui/Skeletons', () => ({ PageSkeleton: () => <div role="status">Loading</div> }))
vi.mock('@/pages/LandingPage', () => ({ LandingPage: () => null }))
vi.mock('@/pages/LoginPage', () => ({ LoginPage: () => null }))
vi.mock('@/pages/NotFoundPage', () => ({ NotFoundPage: () => null }))

const analytics = vi.hoisted(() => {
  let release!: () => void
  const pending = new Promise<void>((resolve) => {
    release = resolve
  })
  return { pending, release, imported: vi.fn() }
})

vi.mock('@/pages/AnalyticsPage', async () => {
  analytics.imported()
  await analytics.pending
  return { AnalyticsPage: () => <h1>Analytics</h1> }
})

const isLazyElement = (element: unknown) =>
  typeof element === 'object' &&
  element !== null &&
  (element as { type?: { $$typeof?: symbol } }).type?.$$typeof === Symbol.for('react.lazy')

describe('router code splitting', () => {
  it('requests analytics only on render and replaces the skeleton when its chunk arrives', async () => {
    const route = PROTECTED_ROUTES.find(({ path }) => path === ROUTES.ANALYTICS)
    expect(analytics.imported).not.toHaveBeenCalled()
    render(route!.element)
    expect(screen.getByRole('status')).toHaveTextContent('Loading')
    expect(screen.queryByRole('heading')).not.toBeInTheDocument()

    analytics.release()
    expect(await screen.findByRole('heading', { name: 'Analytics' })).toBeInTheDocument()
    expect(screen.queryByRole('status')).not.toBeInTheDocument()
    expect(analytics.imported).toHaveBeenCalledTimes(1)
  })

  it.each([ROUTES.LOGIN, ROUTES.NOT_FOUND])('keeps %s eager', (path) => {
    const route = router.routes.find((candidate) => candidate.path === path)
    expect(route?.element).toBeDefined()
    expect(isLazyElement(route?.element)).toBe(false)
  })

  it('does not lazy-load the auth guard layout', () => {
    const guardRoute = router.routes.find((route) => route.children !== undefined)
    expect(guardRoute?.element).toBeDefined()
    expect(isLazyElement(guardRoute?.element)).toBe(false)
  })
})
