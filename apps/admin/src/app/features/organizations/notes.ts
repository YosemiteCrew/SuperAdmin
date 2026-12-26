import 'server-only';
import { prisma } from '@superadmin/database';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import {
  orgNotesBatch,
  orgNotesCheck,
  orgNotesCreate,
  orgNotesDelete,
  orgNotesLegacy,
  orgNotesLegacyKey,
  orgNotesLookup,
  orgNotesMark,
  orgNotesNonempty,
  orgNotesRecent,
  orgNotesRow,
  orgNotesStale,
} from '@/app/lib/native';

import { MAX_NOTES, type OrgNote } from './notesShared';

// Client components import these from ./notesShared directly; re-exported here so
// existing server-side call sites (page, actions, tests) resolve them unchanged.
export { MAX_NOTES, MAX_NOTE_CHARS } from './notesShared';
export type { OrgNote } from './notesShared';

function generateId(): string {
  if (globalThis.crypto?.randomUUID) return globalThis.crypto.randomUUID();
  const bytes = new Uint8Array(8);
  globalThis.crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
}

const noteId = ({ id }: { id: string }) => id;
const milliseconds = (at: Date) => at.getTime();

export async function getOrgNotes(orgId: string): Promise<OrgNote[]> {
  await importLegacyNotes(orgId);
  const rows = await prisma.orgNote.findMany(orgNotesRecent(orgId, MAX_NOTES));
  return rows.map((row) => orgNotesRow(row, noteId, milliseconds));
}

async function importLegacyNotes(orgId: string): Promise<void> {
  const marker = await prisma.orgNoteImport.findUnique(orgNotesLookup(orgId));
  const check = orgNotesCheck(orgId, marker);
  if (!check) return;

  const first = await prisma.orgNote.findFirst(check);
  const key = orgNotesLegacyKey(orgId, first);
  if (key !== null) {
    const { metadata } = await UserMetadataNode.getUserMetadata(key);
    const notes = orgNotesLegacy(metadata.notes);
    if (orgNotesNonempty(notes.length)) {
      await prisma.orgNote.createMany(orgNotesBatch(orgId, notes, (note) => ({ ...note })));
    }
  }
  await prisma.orgNoteImport.upsert(orgNotesMark(orgId));
}

export async function addOrgNote(params: {
  orgId: string;
  actorId: string;
  actorEmail: string;
  content: string;
}): Promise<void> {
  await importLegacyNotes(params.orgId);
  await prisma.orgNote.create(orgNotesCreate(params, generateId, () => params.content.trim()));
  const stale = await prisma.orgNote.findMany(orgNotesStale(params.orgId, MAX_NOTES));
  if (orgNotesNonempty(stale.length)) {
    await prisma.orgNote.deleteMany(orgNotesDelete(stale, noteId));
  }
}
