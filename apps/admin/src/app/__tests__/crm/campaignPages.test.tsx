import { render, screen } from '@testing-library/react';

import ComposePage from '@/app/(routes)/(dashboard)/crm/compose/page';
import DiscordPage from '@/app/(routes)/(dashboard)/crm/discord/page';
import { requireSuperAdmin } from '@/app/config/backend';
import { getDiscordConfig } from '@/app/features/crm/discord/store';

jest.mock('server-only', () => ({}));
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: jest.fn(),
}));
jest.mock('@/app/features/crm/discord/store', () => ({ getDiscordConfig: jest.fn() }));
jest.mock('@/app/(routes)/(dashboard)/crm/compose/actions', () => ({
  sendCampaignAction: jest.fn(),
}));
jest.mock('@/app/(routes)/(dashboard)/crm/discord/actions', () => ({
  broadcastDiscordAction: jest.fn(),
  saveDiscordConfigAction: jest.fn(),
  testDiscordWebhookAction: jest.fn(),
}));

beforeEach(() => {
  jest.clearAllMocks();
});

it('renders the campaign editor and its return link without loading channel settings', async () => {
  render(await ComposePage());

  expect(screen.getByRole('heading', { name: 'New campaign' })).toBeVisible();
  expect(screen.getByRole('link', { name: /Back to CRM/ })).toHaveAttribute('href', '/crm');
  expect(screen.getByLabelText('Subject')).toBeVisible();
  expect(requireSuperAdmin).toHaveBeenCalledWith('page');
  expect(getDiscordConfig).not.toHaveBeenCalled();
});

it('renders the current channel in the announcement form', async () => {
  jest.mocked(getDiscordConfig).mockResolvedValueOnce({
    webhookUrl: '',
    channelName: '#updates',
    notifyOnEvents: true,
  });

  render(await DiscordPage());

  expect(screen.getByRole('heading', { name: 'Discord' })).toBeVisible();
  expect(screen.getByText(/Post campaign notifications/)).toBeVisible();
  expect(screen.getByLabelText(/Channel name/)).toHaveValue('#updates');
  expect(screen.getByRole('link', { name: /Back to CRM/ })).toHaveAttribute('href', '/crm');
});

it('stops before reading channel settings when access is denied', async () => {
  const denied = new Error('not available');
  jest.mocked(requireSuperAdmin).mockRejectedValueOnce(denied);

  await expect(DiscordPage()).rejects.toBe(denied);
  expect(getDiscordConfig).not.toHaveBeenCalled();
});
