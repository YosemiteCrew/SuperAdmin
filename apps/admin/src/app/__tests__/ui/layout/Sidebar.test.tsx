import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { usePathname } from 'next/navigation';
import { renderToString } from 'react-dom/server.node';

import { Sidebar } from '@/app/ui/layout/Sidebar';

const DASHBOARD_LINK_NAME = 'Dashboard';
const ARIA_CURRENT = 'aria-current';
const PAGE = 'page';
const COLLAPSE_KEY = 'yc-admin-sidebar-collapsed';

describe('Sidebar', () => {
  beforeEach(() => {
    (usePathname as jest.Mock).mockReturnValue('/dashboard');
    globalThis.localStorage.clear();
  });

  afterEach(() => {
    jest.restoreAllMocks();
    globalThis.localStorage.clear();
  });

  // The full target-state nav. Listed exhaustively on purpose: an earlier merge
  // silently collided two groups onto one React key, and the previous version of
  // this test only named six rows, so it stayed green through the regression.
  const NAV_GROUPS: ReadonlyArray<readonly [string, readonly string[]]> = [
    ['Overview', ['Dashboard']],
    ['People & access', ['Users', 'Approvals', 'Organizations', 'Invites', 'Admins']],
    // Social was added to the panel after this design was drawn and is reachable
    // from nowhere else, so it belongs in the enumeration rather than being an
    // unexpected 17th link.
    ['CRM', ['Campaigns', 'Requests', 'Discord', 'Social']],
    ['Privacy', ['Consent', 'Data requests']],
    ['Insights', ['Analytics', 'Audit log', 'Health']],
    ['Platform', ['Federation']],
    ['Account', ['Settings']],
  ];
  const NAV_ROWS = NAV_GROUPS.flatMap(([, rows]) => rows);

  it('renders every nav item', () => {
    render(<Sidebar />);
    for (const label of NAV_ROWS) {
      expect(screen.getByRole('link', { name: label })).toBeInTheDocument();
    }
    // Nothing extra, nothing dropped: every row above plus the brand home link.
    expect(screen.getAllByRole('link')).toHaveLength(NAV_ROWS.length + 1);
  });

  it('renders each nav group label exactly once', () => {
    render(<Sidebar />);
    for (const [group] of NAV_GROUPS) {
      // A duplicate label is the collision signature, so assert on all matches
      // rather than getByText, which would throw before we could count them.
      expect(screen.getAllByText(group)).toHaveLength(1);
    }
  });

  it('marks the Dashboard route as current when pathname is /dashboard', () => {
    (usePathname as jest.Mock).mockReturnValue('/dashboard');
    render(<Sidebar />);
    expect(screen.getByRole('link', { name: DASHBOARD_LINK_NAME })).toHaveAttribute(
      ARIA_CURRENT,
      PAGE
    );
  });

  it('marks the Users route as current when on a /users/:id route', () => {
    (usePathname as jest.Mock).mockReturnValue('/users/abc123');
    render(<Sidebar />);
    expect(screen.getByRole('link', { name: 'Users' })).toHaveAttribute(ARIA_CURRENT, PAGE);
  });

  it.each([
    ['/crm/requests', 'Requests'],
    ['/crm/discord', 'Discord'],
    ['/crm', 'Campaigns'],
  ])('marks exactly one entry as current on %s', (pathname, name) => {
    (usePathname as jest.Mock).mockReturnValue(pathname);
    render(<Sidebar />);

    const current = screen
      .getAllByRole('link')
      .filter((link) => link.getAttribute(ARIA_CURRENT) === PAGE);
    expect(current.map((link) => link.textContent)).toEqual([name]);
  });

  it('does NOT mark Dashboard active on /users routes (exact match for /dashboard)', () => {
    (usePathname as jest.Mock).mockReturnValue('/users');
    render(<Sidebar />);
    expect(screen.getByRole('link', { name: DASHBOARD_LINK_NAME })).not.toHaveAttribute(
      ARIA_CURRENT,
      PAGE
    );
  });

  it('renders the collapse toggle button', () => {
    render(<Sidebar />);
    expect(
      screen.getByRole('button', { name: /collapse sidebar|expand sidebar/i })
    ).toBeInTheDocument();
  });

  it('opens and closes the phone navigation', () => {
    render(<Sidebar />);
    const openButton = screen.getByRole('button', { name: 'Open navigation' });
    expect(openButton).toHaveAttribute('aria-expanded', 'false');

    fireEvent.click(openButton);
    const closeButtons = screen.getAllByRole('button', { name: 'Close navigation' });
    expect(closeButtons[0]).toHaveAttribute('aria-expanded', 'true');
    fireEvent.click(closeButtons[1]);
    expect(screen.getByRole('button', { name: 'Open navigation' })).toHaveAttribute(
      'aria-expanded',
      'false'
    );
  });

  it.each(['Users', 'Yosemite Crew Super Admin home'])(
    'closes the phone navigation after choosing %s',
    (name) => {
      render(<Sidebar />);
      fireEvent.click(screen.getByRole('button', { name: 'Open navigation' }));
      fireEvent.click(screen.getByRole('link', { name }));
      expect(screen.getByRole('button', { name: 'Open navigation' })).toHaveAttribute(
        'aria-expanded',
        'false'
      );
    }
  );

  it('renders without an active route when the pathname is null', () => {
    (usePathname as jest.Mock).mockReturnValue(null);
    render(<Sidebar />);
    expect(screen.getByRole('link', { name: DASHBOARD_LINK_NAME })).not.toHaveAttribute(
      ARIA_CURRENT,
      PAGE
    );
  });

  it('keeps the active route when hydration restores a collapsed sidebar', () => {
    jest.mocked(usePathname).mockReturnValue('/crm/requests/ticket');
    globalThis.localStorage.setItem(COLLAPSE_KEY, '1');
    const container = document.createElement('div');
    container.append(document.createRange().createContextualFragment(renderToString(<Sidebar />)));
    const server = within(container);
    const current = server.getByRole('link', { name: 'Requests', current: PAGE });
    expect(current).toHaveAttribute('href', '/crm/requests');
    expect(container).toContainElement(server.getByRole('button', { name: 'Collapse sidebar' }));

    const onRecoverableError = jest.fn();
    document.body.appendChild(container);
    render(<Sidebar />, { container, hydrate: true, onRecoverableError });
    expect(onRecoverableError).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Expand sidebar' })).toBeInTheDocument();
    const collapsed = screen.getByRole('link', { name: 'Requests', current: PAGE });
    expect(collapsed).toHaveAttribute('href', '/crm/requests');
    fireEvent.click(collapsed);
    expect(screen.getByRole('button', { name: 'Open navigation' })).toHaveAttribute(
      'aria-expanded',
      'false'
    );
  });

  it('starts collapsed when the stored preference is set', () => {
    globalThis.localStorage.setItem(COLLAPSE_KEY, '1');
    render(<Sidebar />);
    expect(screen.getByRole('button', { name: /expand sidebar/i })).toBeInTheDocument();
    // Route links remain reachable by their accessible (sr-only) names.
    expect(screen.getByRole('link', { name: 'Users' })).toBeInTheDocument();
  });

  it('toggles and persists the collapsed preference when the button is clicked', () => {
    render(<Sidebar />);
    const toggle = screen.getByRole('button', { name: /collapse sidebar/i });
    fireEvent.click(toggle);
    expect(globalThis.localStorage.getItem(COLLAPSE_KEY)).toBe('1');
    expect(screen.getByRole('button', { name: /expand sidebar/i })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /expand sidebar/i }));
    expect(globalThis.localStorage.getItem(COLLAPSE_KEY)).toBe('0');
    expect(screen.getByRole('button', { name: /collapse sidebar/i })).toBeInTheDocument();
  });

  it('reacts to a storage event for the collapse key and ignores other keys', () => {
    render(<Sidebar />);
    expect(screen.getByRole('button', { name: /collapse sidebar/i })).toBeInTheDocument();

    act(() => {
      globalThis.dispatchEvent(new StorageEvent('storage', { key: 'unrelated-key' }));
    });
    expect(screen.getByRole('button', { name: /collapse sidebar/i })).toBeInTheDocument();

    globalThis.localStorage.setItem(COLLAPSE_KEY, '1');
    act(() => {
      globalThis.dispatchEvent(new StorageEvent('storage', { key: COLLAPSE_KEY }));
    });
    expect(screen.getByRole('button', { name: /expand sidebar/i })).toBeInTheDocument();
  });

  it('falls back to expanded when reading localStorage throws', () => {
    jest.spyOn(globalThis.localStorage.__proto__, 'getItem').mockImplementation(() => {
      throw new Error('blocked');
    });
    render(<Sidebar />);
    expect(screen.getByRole('button', { name: /collapse sidebar/i })).toBeInTheDocument();
  });

  it('swallows errors when writing the preference fails', () => {
    jest.spyOn(globalThis.localStorage.__proto__, 'setItem').mockImplementation(() => {
      throw new Error('quota');
    });
    render(<Sidebar />);
    const toggle = screen.getByRole('button', { name: /collapse sidebar/i });
    // The write throws and is swallowed; since the collapsed state is derived
    // from storage, it stays expanded rather than crashing.
    expect(() => fireEvent.click(toggle)).not.toThrow();
    expect(screen.getByRole('button', { name: /collapse sidebar/i })).toBeInTheDocument();
  });
});

it.each(['UnknownIcon', 'constructor'])('rejects an unregistered sidebar icon %s', (icon) => {
  jest.isolateModules(() => {
    const { groups } = jest.requireActual<typeof import('@/app/ui/layout/navigation.json')>(
      '@/app/ui/layout/navigation.json'
    );
    groups[0].routes[0].icon = icon;
    expect(() => jest.requireActual('@/app/ui/layout/nav')).toThrow('Unknown navigation icon');
  });
});
