import { render, screen, within } from '@testing-library/react';
import { usePathname } from 'next/navigation';

import { Header } from '@/app/ui/layout/Header';
import { Sidebar } from '@/app/ui/layout/Sidebar';

jest.mock('supertokens-auth-react/recipe/emailpassword', () => ({
  signOut: jest.fn(),
}));

function Navigation() {
  return (
    <>
      <Header email="reader@example.test" firstName={null} lastName={null} />
      <Sidebar />
    </>
  );
}

it('keeps the section title and current destination in sync during navigation', () => {
  const pathname = jest.mocked(usePathname);
  pathname.mockReturnValue('/crm');
  const { rerender } = render(<Navigation />);

  const destinations = [
    ['/crm/compose', 'New campaign', '/crm'],
    ['/crm/compose/preview', 'New campaign', '/crm'],
    ['/crm/requests/ticket', 'Contact requests', '/crm/requests'],
    ['/crm/requests-archive', 'Campaigns', '/crm'],
    ['/crm/discord', 'Discord', '/crm/discord'],
    ['/dashboard/summary', 'Dashboard', null],
    ['/dashboard', 'Dashboard', '/dashboard'],
    ['/users-extra', 'Overview', null],
    ['/users/例', 'Users', '/users'],
  ] as const;
  for (const [path, title, current] of destinations) {
    pathname.mockReturnValue(path);
    rerender(<Navigation />);
    expect(within(screen.getByRole('banner')).getByText(title)).toBeInTheDocument();
    const sidebar = within(screen.getByRole('navigation', { name: 'Main navigation' }));
    const selected = sidebar.queryAllByRole('link', { current: 'page' });
    expect(selected.map((link) => link.getAttribute('href'))).toEqual(current ? [current] : []);
  }
});
