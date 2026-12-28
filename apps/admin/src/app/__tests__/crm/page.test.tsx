import { render, screen, within } from '@testing-library/react';

import CrmPage from '@/app/(routes)/(dashboard)/crm/page';
import { campaignQuery, mergeCampaigns } from '@/app/lib/native';

jest.mock('server-only', () => ({}));
jest.mock('@/app/lib/native', () => {
  const api = jest.requireActual('@/app/lib/native');
  return {
    ...api,
    campaignQuery: jest.fn(api.campaignQuery),
    mergeCampaigns: jest.fn(api.mergeCampaigns),
  };
});

const init = jest.fn();
const authorize = jest.fn();
const history = jest.fn();
const metadata = jest.fn();
const settings = { plunkApiKey: '', plunkApiEndpoint: 'https://mail.example.test' };

jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: () => init(),
  requireSuperAdmin: (kind: string) => authorize(kind),
}));
jest.mock('@/app/config/env.server', () => ({
  get serverEnv() {
    return settings;
  },
}));
jest.mock('@superadmin/database', () => ({
  prisma: { crmCampaign: { findMany: (query: unknown) => history(query) } },
}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  __esModule: true,
  default: { getUserMetadata: (key: string) => metadata(key) },
}));
jest.mock('@/app/(routes)/(dashboard)/crm/SyncContactsButton', () => ({
  SyncContactsButton: () => <button type="button">Sync</button>,
}));

const sentAt = new Date('2024-02-29T23:59:00Z');
const message = {
  id: 'm1',
  subject: 'Spring',
  preview: '',
  audience: 'admins',
  sentCount: 7,
  failedCount: 0,
  sentAt,
  sentBy: 'sender',
  sentByEmail: 'sender@example.test',
};

beforeEach(() => {
  jest.clearAllMocks();
  authorize.mockResolvedValue({});
  history.mockResolvedValue([]);
  metadata.mockResolvedValue({ metadata: {} });
  settings.plunkApiKey = '';
});

it('stops before reading either source when page access fails', async () => {
  const denied = new Error('Access denied');
  authorize.mockRejectedValueOnce(denied);
  await expect(CrmPage()).rejects.toBe(denied);
  expect(init.mock.invocationCallOrder[0]).toBeLessThan(authorize.mock.invocationCallOrder[0]);
  expect(authorize).toHaveBeenCalledWith('page');
  expect(history).not.toHaveBeenCalled();
  expect(metadata).not.toHaveBeenCalled();
});

it('shows both idle integrations, the empty message and the existing destinations', async () => {
  render(await CrmPage());
  expect(screen.getAllByText('Not set')).toHaveLength(2);
  expect(screen.getByText('No webhook configured')).toBeVisible();
  expect(screen.getByTitle(settings.plunkApiEndpoint)).toBeVisible();
  expect(screen.getByText('No campaigns sent yet.')).toBeVisible();
  expect(screen.queryByRole('table')).not.toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Sync' })).toBeVisible();
  expect(screen.getAllByRole('link').map((link) => link.getAttribute('href'))).toEqual([
    '/crm/compose',
    '/crm/compose',
    '/crm/discord',
  ]);
  expect(screen.getByText(/^Last 50 campaigns are kept\./)).toBeVisible();
});

it('keeps current rows ahead of earlier sends and displays failure counts only when positive', async () => {
  settings.plunkApiKey = 'configured';
  history.mockResolvedValueOnce([message]);
  const earlier = { ...message, id: 'older', subject: 'Prior', sentAt: 0, failedCount: 2 };
  const replaced = { ...earlier, id: message.id, subject: 'Replaced' };
  const config = {
    webhookUrl: 'https://chat.example.test',
    channelName: 'News',
    notifyOnEvents: false,
  };
  metadata.mockImplementation(async (id: string) => ({
    metadata: id === 'superadmin:crm-campaigns' ? { campaigns: [earlier, replaced] } : { config },
  }));
  render(await CrmPage());
  const rows = within(screen.getByRole('table')).getAllByRole('row');
  expect(rows).toHaveLength(3);
  const recent = within(rows[1]).getAllByRole('cell');
  expect(recent.map((cell) => cell.textContent)).toEqual([
    message.subject,
    message.audience,
    '7',
    sentAt.toLocaleString('en-US', {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
      hour: 'numeric',
      minute: '2-digit',
    }),
    message.sentByEmail,
  ]);
  expect(within(rows[2]).getByText('Prior')).toBeVisible();
  expect(within(rows[2]).getByText('(2 failed)')).toBeVisible();
  expect(screen.getByText('Configured')).toBeVisible();
  expect(screen.getByText('Connected')).toBeVisible();
  expect(screen.getByTitle(config.channelName)).toBeVisible();
});

it('shows the active channel fallback without exposing its destination', async () => {
  const config = { webhookUrl: 'https://chat.example.test', channelName: '', notifyOnEvents: true };
  metadata.mockResolvedValue({ metadata: { config } });
  const { container } = render(await CrmPage());
  expect(screen.getByTitle('Webhook active')).toBeVisible();
  expect(container.innerHTML).not.toContain(config.webhookUrl);
});

it('propagates a failed campaign read without rendering a partial history', async () => {
  const failure = new Error('History unavailable');
  history.mockRejectedValueOnce(failure);
  await expect(CrmPage()).rejects.toBe(failure);
  expect(metadata).toHaveBeenCalledTimes(2);
});

it('shows the limit from the same ordered query used to read the history', async () => {
  const query = { orderBy: [{ sentAt: 'desc' }, { id: 'desc' }], take: 3 } as const;
  jest.mocked(campaignQuery).mockReturnValueOnce({ orderBy: [...query.orderBy], take: query.take });
  render(await CrmPage());
  expect(history).toHaveBeenCalledWith(query);
  expect(campaignQuery).toHaveBeenCalledTimes(1);
  expect(screen.getByText(/^Last 3 campaigns are kept\./)).toBeVisible();
});

it('keeps mixed connection states, untrusted text and nonpositive failures separate', async () => {
  const subject = '<New & updated>';
  const entries = [
    { ...message, id: 'a', subject, sentCount: 0, failedCount: -1 },
    { ...message, id: 'b', subject: 'Reply', failedCount: 1, audience: 'all' },
  ];
  history.mockResolvedValue(entries);
  settings.plunkApiKey = 'present';
  metadata.mockResolvedValue({ metadata: { config: { channelName: 'No destination' } } });
  const { container } = render(await CrmPage());
  expect(screen.getByText('Configured')).toBeVisible();
  expect(screen.getByText('Not set')).toBeVisible();
  expect(screen.getByTitle('No webhook configured')).toBeVisible();
  expect(screen.queryByText('No destination')).not.toBeInTheDocument();
  expect(screen.getAllByRole('columnheader').map((cell) => cell.textContent)).toEqual([
    'Subject',
    'Audience',
    'Sent',
    'Date',
    'By',
  ]);
  const [, reply, update] = screen.getAllByRole('row');
  expect(within(reply).getByText('Reply')).toBeVisible();
  expect(within(reply).getAllByRole('cell')[2].textContent).toBe('7(1 failed)');
  expect(within(update).getByText(subject)).toBeVisible();
  expect(within(update).getAllByRole('cell')[2].textContent).toBe('0');
  expect(container.innerHTML).toContain('&lt;New &amp; updated&gt;');
});

it('propagates a row rendering error before reading later entries', async () => {
  const marker = new Error('row stopped');
  const later = jest.fn(() => 'Later');
  const row = { ...message, sentAt: sentAt.getTime(), audience: 'admins' as const };
  jest.mocked(mergeCampaigns).mockReturnValueOnce([
    {
      ...row,
      get subject(): string {
        throw marker;
      },
    },
    {
      ...row,
      id: 'm2',
      get subject() {
        return later();
      },
    },
  ]);
  await expect(CrmPage()).rejects.toBe(marker);
  expect(later).not.toHaveBeenCalled();
});
