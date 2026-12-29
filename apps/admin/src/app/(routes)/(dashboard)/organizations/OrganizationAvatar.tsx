import type { BusinessType } from '@/app/features/organizations/types';
import { organizationAvatarDimension } from '@/app/lib/native';

import { organizationVisual } from './organizationVisual';

export function OrganizationAvatar({
  type,
  size = 36,
}: Readonly<{ type: BusinessType; size?: number }>) {
  const { Icon, background, color } = organizationVisual(type);
  return (
    <span
      aria-hidden
      className="flex flex-none items-center justify-center"
      style={{
        width: size,
        height: size,
        borderRadius: organizationAvatarDimension(Number(size), false),
        background,
        color,
      }}
    >
      <Icon size={organizationAvatarDimension(Number(size), true)} />
    </span>
  );
}
