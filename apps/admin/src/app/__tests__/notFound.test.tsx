import { render, screen } from '@testing-library/react';

import DashboardNotFound from '@/app/(routes)/(dashboard)/not-found';
import NotFound from '@/app/not-found';

describe('not-found page', () => {
  it.each([
    ['outside the panel', NotFound, 1],
    ['inside the panel', DashboardNotFound, 0],
  ])('says the page is missing and links back, %s', (_where, Page, landmarks) => {
    render(<Page />);

    expect(screen.getByRole('heading', { name: 'Page not found' })).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Back to the dashboard' })).toHaveAttribute(
      'href',
      '/dashboard'
    );
    // The panel layout owns the main landmark; a second one would nest.
    expect(screen.queryAllByRole('main')).toHaveLength(landmarks);
  });
});
