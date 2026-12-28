jest.mock('server-only', () => ({}));
jest.mock('next/cache', () => ({ revalidatePath: jest.fn() }));

jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: jest.fn(),
}));

jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { getUser: jest.fn() },
}));

jest.mock('@/app/features/audit/store', () => ({
  recordAuditEvent: jest.fn(),
}));

jest.mock('@/app/features/organizations/notes', () => ({
  ...jest.requireActual('@/app/features/organizations/notesShared'),
  addOrgNote: jest.fn(),
}));

import SuperTokens from 'supertokens-node';
import { revalidatePath } from 'next/cache';
import { requireSuperAdmin } from '@/app/config/backend';
import { recordAuditEvent } from '@/app/features/audit/store';
import { addOrgNote } from '@/app/features/organizations/notes';
import { addNoteAction } from '@/app/(routes)/(dashboard)/organizations/[id]/noteActions';

const mockRequireSuperAdmin = requireSuperAdmin as jest.MockedFunction<typeof requireSuperAdmin>;
const mockGetUser = SuperTokens.getUser as jest.MockedFunction<typeof SuperTokens.getUser>;
const mockAddNote = addOrgNote as jest.MockedFunction<typeof addOrgNote>;
const mockAudit = recordAuditEvent as jest.MockedFunction<typeof recordAuditEvent>;
const mockRevalidate = revalidatePath as jest.MockedFunction<typeof revalidatePath>;

it('does not read, add, audit, or revalidate when the caller is not a super admin', async () => {
  mockRequireSuperAdmin.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
  const formData = new FormData();
  formData.set('orgId', 'org-1');
  formData.set('content', 'Call the clinic back tomorrow');

  const read = jest.spyOn(formData, 'get');
  await expect(addNoteAction(formData)).rejects.toThrow('NEXT_REDIRECT');
  expect(read).not.toHaveBeenCalled();

  expect(mockGetUser).not.toHaveBeenCalled();
  expect(mockAddNote).not.toHaveBeenCalled();
  expect(mockAudit).not.toHaveBeenCalled();
  expect(mockRevalidate).not.toHaveBeenCalled();
});

function noteForm(orgId: string, content: string): FormData {
  const data = new FormData();
  data.set('orgId', orgId);
  data.set('content', content);
  return data;
}

beforeEach(() => {
  jest.resetAllMocks();
  mockRequireSuperAdmin.mockResolvedValue({ userId: 'writer' });
});

it.each([
  ['missing organization', ' \uFEFF', 'Reminder', 'Missing org'],
  ['blank note', 'org-1', '\u00a0\uFEFF\n', 'Note is empty'],
  [
    'over the limit before trimming',
    'org-1',
    '🐾'.repeat(1000) + ' ',
    'Note too long (max 2000 characters)',
  ],
])('rejects %s before looking up an author', async (_, orgId, content, error) => {
  await expect(addNoteAction(noteForm(orgId, content))).resolves.toEqual({ error });
  expect(mockRequireSuperAdmin).toHaveBeenCalledTimes(1);
  expect(mockGetUser).not.toHaveBeenCalled();
  expect(mockAddNote).not.toHaveBeenCalled();
  expect(mockAudit).not.toHaveBeenCalled();
  expect(mockRevalidate).not.toHaveBeenCalled();
});

it('saves a full length note and refreshes the same organization after the audit', async () => {
  const content = '🐾'.repeat(1000);
  const form = noteForm('org-7', content);
  const read = jest.spyOn(form, 'get');
  const order: string[] = [];
  mockGetUser.mockResolvedValueOnce(undefined);
  mockAddNote.mockImplementationOnce(async () => {
    await Promise.resolve();
    order.push('saved');
  });
  mockAudit.mockImplementationOnce(async () => {
    await Promise.resolve();
    order.push('audited');
  });
  mockRevalidate.mockImplementationOnce(() => {
    order.push('refreshed');
  });

  await expect(addNoteAction(form)).resolves.toEqual({});
  expect(mockRequireSuperAdmin.mock.invocationCallOrder[0]).toBeLessThan(
    read.mock.invocationCallOrder[0]
  );
  expect(mockGetUser).toHaveBeenCalledWith('writer');
  expect(mockAddNote).toHaveBeenCalledWith({
    orgId: 'org-7',
    actorId: 'writer',
    actorEmail: 'writer',
    content,
  });
  expect(mockAudit).toHaveBeenCalledWith({
    action: 'org.note_add',
    actorId: 'writer',
    targetType: 'organization',
    targetId: 'org-7',
  });
  expect(mockRevalidate).toHaveBeenCalledWith('/organizations/org-7');
  expect(order).toEqual(['saved', 'audited', 'refreshed']);
});

it('propagates a failed write without recording a completed action', async () => {
  const failure = new Error('Write failed');
  mockAddNote.mockRejectedValueOnce(failure);
  await expect(addNoteAction(noteForm('org-1', 'Reminder'))).rejects.toBe(failure);
  expect(mockAudit).not.toHaveBeenCalled();
  expect(mockRevalidate).not.toHaveBeenCalled();
});

it('leaves the page unchanged when recording the action fails', async () => {
  const failure = new Error('Recording failed');
  mockAudit.mockRejectedValueOnce(failure);
  await expect(addNoteAction(noteForm('org-1', 'Reminder'))).rejects.toBe(failure);
  expect(mockAddNote).toHaveBeenCalledTimes(1);
  expect(mockRevalidate).not.toHaveBeenCalled();
});
