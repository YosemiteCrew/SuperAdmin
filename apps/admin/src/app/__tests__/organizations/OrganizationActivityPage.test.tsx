import { render, screen } from '@testing-library/react';

const getOrganization = jest.fn();
const getAuditEventsForTarget = jest.fn();

jest.mock('@/app/config', () => ({
  config: {
    api: {
      baseUrls: {
        production: 'https://api.example.com',
        development: 'https://api-dev.example.com',
      },
    },
  },
}));
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: jest.fn().mockResolvedValue(undefined),
}));
jest.mock('next/headers', () => ({
  headers: jest.fn().mockResolvedValue({ get: () => 'session=present' }),
}));
jest.mock('@/app/features/organizations/services/organizationsService', () => ({
  getOrganization: (...args: unknown[]) => getOrganization(...args),
}));
jest.mock('@/app/features/audit/store', () => ({
  getAuditEventsForTarget: (...args: unknown[]) => getAuditEventsForTarget(...args),
}));
jest.mock('@/app/features/audit/AuditTimeline', () => ({
  AuditTimeline: jest.fn(() => <div data-testid="audit-timeline" />),
}));

import OrgActivityPage, {
  generateMetadata,
} from '@/app/(routes)/(dashboard)/organizations/[id]/activity/page';

beforeEach(() => {
  jest.clearAllMocks();
  getOrganization.mockResolvedValue({ id: 'org-1', name: 'Development Vet' });
  getAuditEventsForTarget.mockResolvedValue([]);
});

describe('OrgActivityPage', () => {
  it('summarizes the four most frequent actions in first-seen order for ties', async () => {
    getAuditEventsForTarget.mockResolvedValueOnce(
      [
        'archived',
        'org.verify',
        'org.suspend',
        'org.verify',
        'org.reactivate',
        'past',
        'archived',
        'org.verify',
      ].map((action) => ({ action }))
    );
    render(
      await OrgActivityPage({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({}),
      })
    );
    expect(getAuditEventsForTarget).toHaveBeenCalledWith('org-1', 50);
    const summary = screen.getByText('Verified business').closest('section');
    expect(summary).toHaveTextContent(
      '3Verified business2archived1Suspended business1Reactivated business'
    );
    expect(screen.queryByText('past')).not.toBeInTheDocument();
  });

  it('falls back to the activity title when the organization is missing', async () => {
    getOrganization.mockRejectedValueOnce(new Error('Missing'));
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'missing' }),
        searchParams: Promise.resolve({}),
      })
    ).resolves.toEqual({ title: 'Organization Activity' });
  });

  it('keeps activity visible when the organization cannot be loaded', async () => {
    const { headers } = jest.requireMock('next/headers') as { headers: jest.Mock };
    headers.mockResolvedValueOnce({ get: () => null });
    getOrganization.mockRejectedValueOnce(new Error('Not connected'));
    render(
      await OrgActivityPage({
        params: Promise.resolve({ id: 'missing' }),
        searchParams: Promise.resolve({ env: 'development' }),
      })
    );
    expect(getOrganization).toHaveBeenCalledWith('missing', {
      headers: { cookie: '' },
      baseUrl: 'https://api-dev.example.com',
    });
    expect(screen.getByRole('link', { name: '← Back to organization' })).toHaveAttribute(
      'href',
      '/organizations/missing?env=development'
    );
    expect(screen.getByTestId('audit-timeline')).toBeInTheDocument();
  });

  it('propagates unavailable request headers before attempting title lookup', async () => {
    const { headers } = jest.requireMock('next/headers') as { headers: jest.Mock };
    const failure = new Error('Request unavailable');
    headers.mockRejectedValueOnce(failure);
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({}),
      })
    ).rejects.toBe(failure);
    expect(getOrganization).not.toHaveBeenCalled();
  });

  it('loads and links back through the selected backend environment', async () => {
    render(
      await OrgActivityPage({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: 'development' }),
      })
    );

    expect(getOrganization).toHaveBeenCalledWith(
      'org-1',
      expect.objectContaining({
        headers: { cookie: 'session=present' },
        baseUrl: 'https://api-dev.example.com',
      })
    );
    expect(screen.getByRole('link', { name: '← Back to Development Vet' })).toHaveAttribute(
      'href',
      '/organizations/org-1?env=development'
    );
  });

  it('rejects a repeated environment parameter', async () => {
    render(
      await OrgActivityPage({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: ['development', 'production'] }),
      })
    );

    expect(getOrganization).toHaveBeenCalledWith(
      'org-1',
      expect.objectContaining({ baseUrl: 'https://api.example.com' })
    );
    expect(screen.getByRole('link', { name: '← Back to Development Vet' })).toHaveAttribute(
      'href',
      '/organizations/org-1'
    );
  });

  it('loads metadata from the selected backend environment', async () => {
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: 'development' }),
      })
    ).resolves.toEqual({ title: 'Development Vet - Activity' });
    expect(getOrganization).toHaveBeenCalledWith(
      'org-1',
      expect.objectContaining({
        headers: { cookie: 'session=present' },
        baseUrl: 'https://api-dev.example.com',
      })
    );
  });

  it('rejects a repeated metadata environment parameter', async () => {
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: ['development', 'production'] }),
      })
    ).resolves.toEqual({ title: 'Development Vet - Activity' });
    expect(getOrganization).toHaveBeenCalledWith(
      'org-1',
      expect.objectContaining({ baseUrl: 'https://api.example.com' })
    );
  });

  it('does not read a private organization before authorization', async () => {
    const { requireSuperAdmin } = jest.requireMock('@/app/config/backend') as {
      requireSuperAdmin: jest.Mock;
    };
    requireSuperAdmin.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: 'development' }),
      })
    ).rejects.toThrow('NEXT_REDIRECT');
    expect(getOrganization).not.toHaveBeenCalled();
  });

  it('keeps the original event list and the scoped history link', async () => {
    const { AuditTimeline } = jest.requireMock('@/app/features/audit/AuditTimeline') as {
      AuditTimeline: jest.Mock;
    };
    const events = [{ action: 'constructor' }, { action: 'old.\ud800' }];
    getAuditEventsForTarget.mockResolvedValueOnce(events);
    render(
      await OrgActivityPage({
        params: Promise.resolve({ id: 'a/b 飯' }),
        searchParams: Promise.resolve({ env: 'development' }),
      })
    );
    expect(getAuditEventsForTarget).toHaveBeenCalledWith('a/b 飯', 50);
    expect(screen.getByRole('link', { name: '← Back to Development Vet' })).toHaveAttribute(
      'href',
      '/organizations/a%2Fb%20%E9%A3%AF?env=development'
    );
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent(
      'Development Vet - Activity'
    );
    expect(screen.getByText('constructor')).toBeInTheDocument();
    expect(screen.getByText(events[1].action)).toBeInTheDocument();
    const [props] = AuditTimeline.mock.calls[0];
    expect(props.events).toBe(events);
    expect(props).toEqual({
      events,
      showTarget: false,
      emptyMessage: 'No admin actions have been recorded for this organization yet.',
    });
    const link = screen.getByRole('link', { name: 'audit log' });
    expect(link).toHaveAttribute('href', '/audit');
    expect(link.parentElement).toHaveTextContent(
      'Showing the most recent 50 events. Full history is in the audit log.'
    );
  });

  it('omits empty summaries and keeps an explicitly empty back label', async () => {
    getOrganization.mockResolvedValueOnce({ name: '' });
    const { container } = render(
      await OrgActivityPage({
        params: Promise.resolve({ id: 'empty' }),
        searchParams: Promise.resolve({}),
      })
    );
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Organization activity');
    expect(screen.getByRole('link', { name: '← Back to' })).toHaveAttribute(
      'href',
      '/organizations/empty'
    );
    expect(container.querySelectorAll('section')).toHaveLength(1);
    expect(screen.getByRole('heading', { level: 2 })).toHaveTextContent('Event history');
    expect(screen.getByTestId('audit-timeline')).toBeInTheDocument();
  });

  it('stops before reading the organization or history when access is denied', async () => {
    const { requireSuperAdmin } = jest.requireMock('@/app/config/backend') as {
      requireSuperAdmin: jest.Mock;
    };
    const { headers } = jest.requireMock('next/headers') as { headers: jest.Mock };
    const denied = new Error('NEXT_REDIRECT');
    requireSuperAdmin.mockRejectedValueOnce(denied);
    const readId = jest.fn(() => 'private');
    await expect(
      OrgActivityPage({
        params: Promise.resolve({
          get id() {
            return readId();
          },
        }),
        searchParams: Promise.resolve({}),
      })
    ).rejects.toBe(denied);
    expect(requireSuperAdmin).toHaveBeenCalledWith('page');
    expect(readId).not.toHaveBeenCalled();
    expect(headers).not.toHaveBeenCalled();
    expect(getOrganization).not.toHaveBeenCalled();
    expect(getAuditEventsForTarget).not.toHaveBeenCalled();
  });

  it('propagates the history read failure after an unavailable name', async () => {
    const failure = new Error('History unavailable');
    getOrganization.mockRejectedValueOnce(new Error('Organization unavailable'));
    getAuditEventsForTarget.mockRejectedValueOnce(failure);
    await expect(
      OrgActivityPage({
        params: Promise.resolve({ id: 'missing' }),
        searchParams: Promise.resolve({}),
      })
    ).rejects.toBe(failure);
    expect(getAuditEventsForTarget).toHaveBeenCalledWith('missing', 50);
  });
});
