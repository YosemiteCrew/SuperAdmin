import { IoBusinessOutline, IoCutOutline, IoHomeOutline, IoMedkitOutline } from 'react-icons/io5';

import type { BusinessType } from '@/app/features/organizations/types';
import visuals from '@/app/features/organizations/visuals.json';

type Visual = {
  Icon: typeof IoBusinessOutline;
  background: string;
  color: string;
};

const icons = new Map([
  ['Medkit', IoMedkitOutline],
  ['Cut', IoCutOutline],
  ['Home', IoHomeOutline],
  ['Business', IoBusinessOutline],
]);

function bindVisual({ icon, background, color }: typeof visuals.fallback): Visual {
  const Icon = icons.get(icon);
  if (!Icon) throw new Error(`Unknown organization icon: ${icon}`);
  return { Icon, background, color };
}

const choices: Record<BusinessType, typeof visuals.fallback> = visuals.types;
const TYPE_VISUALS: Record<string, Visual | undefined> = Object.fromEntries(
  Object.entries(choices).map(([type, choice]) => [type, bindVisual(choice)])
);
const FALLBACK = bindVisual(visuals.fallback);

export function organizationVisual(type: BusinessType): Visual {
  return TYPE_VISUALS[type] ?? FALLBACK;
}
