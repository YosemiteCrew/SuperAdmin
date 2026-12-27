import 'server-only';

import SessionNode from 'supertokens-node/recipe/session';
import type { SessionInformation } from 'supertokens-node/recipe/session/types';

import { settingsSessionIndices } from '@/app/lib/native';

/** Keep the original display order when a session expires during the lookup. */
export async function loadSessions(userId: string): Promise<SessionInformation[]> {
  try {
    const handles = await SessionNode.getAllSessionHandlesForUser(userId);
    const sessions = await Promise.all(
      handles.map((handle) => SessionNode.getSessionInformation(handle).catch(() => undefined))
    );
    return settingsSessionIndices(sessions.map(Boolean)).map((index) => sessions[index]!);
  } catch {
    return [];
  }
}
