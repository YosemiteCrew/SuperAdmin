import 'server-only';
import { disableChange } from '@/app/lib/native';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

/**
 * Durably disables an account and reports whether its state changed, so callers
 * audit only real changes. An account that is already disabled keeps its
 * original disabledAt. The exception is a disable owned by an approval
 * rejection: a manual Disable takes it over (clears rejectionDisabled) so a
 * later approval no longer lifts it, which is a real change.
 */
export async function disableAccount(userId: string): Promise<boolean> {
  const { metadata } = await UserMetadataNode.getUserMetadata(userId);
  const change = disableChange(metadata);
  if (change === 'unchanged') return false;
  await UserMetadataNode.updateUserMetadata(
    userId,
    change === 'manual' ? { rejectionDisabled: null } : { disabledAt: Date.now() }
  );
  return true;
}
