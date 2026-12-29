/**
 * Client-safe org-note constants and types. Kept out of notes.ts (which is
 * `server-only` and imports SuperTokens) so client components such as
 * OrgNotes.tsx can use the character limit and the OrgNote shape without
 * dragging server-only code into the browser bundle.
 */
import visuals from './visuals.json';

export const MAX_NOTES = visuals.notes.history;
export const MAX_NOTE_CHARS = visuals.notes.characters;

export interface OrgNote {
  id: string;
  actorId: string;
  actorEmail: string;
  content: string;
  at: number;
}
