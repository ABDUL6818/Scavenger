import { fireEvent, render, screen } from '@testing-library/react'
import { Inbox } from 'lucide-react'
import { describe, expect, it, vi } from 'vitest'

import { EmptyState } from './index'

describe('shared EmptyState', () => {
  it('renders title, description, and optional icon for an empty collection', () => {
    const { container } = render(
      <EmptyState icon={Inbox} title="No messages" description="Your inbox is empty" />
    )

    expect(screen.getByRole('heading', { name: 'No messages' })).toBeInTheDocument()
    expect(screen.getByText('Your inbox is empty')).toBeInTheDocument()
    expect(container.querySelector('svg')).toBeInTheDocument()
    expect(screen.queryByRole('button')).not.toBeInTheDocument()
  })

  it('renders an optional recovery action and invokes it once', () => {
    const onClick = vi.fn()
    render(<EmptyState title="No results" action={{ label: 'Clear filters', onClick }} />)

    fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }))
    expect(onClick).toHaveBeenCalledTimes(1)
  })

  it('accepts layout classes from consuming pages', () => {
    const { container } = render(<EmptyState title="No waste" className="min-h-40" />)
    expect(container.firstElementChild).toHaveClass('min-h-40')
  })
})
