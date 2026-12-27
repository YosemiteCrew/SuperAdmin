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
  AuditTimeline: () => <div data-testid="audit-timeline" />,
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
});
