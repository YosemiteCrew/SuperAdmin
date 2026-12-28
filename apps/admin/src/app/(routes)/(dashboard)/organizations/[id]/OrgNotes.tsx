import { createElement } from 'react';

import type { OrgNote } from '@/app/features/organizations/notesShared';
import { noteHistory } from '@/app/lib/native';

import { NoteForm } from './NoteForm';

function formatNoteDate(at: number): string {
  return new Date(at).toLocaleString('en-US', {
    month: 'short',
    day: 'numeric',
    year: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
    timeZone: 'UTC',
  });
}

export function OrgNotes({ orgId, notes }: { readonly orgId: string; readonly notes: OrgNote[] }) {
  return (
    <div>
      <NoteForm orgId={orgId} />
      {noteHistory(notes, formatNoteDate, createElement)}
    </div>
  );
}
