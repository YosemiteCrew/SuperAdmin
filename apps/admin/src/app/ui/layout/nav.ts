import type { IconType } from 'react-icons';
import {
  IoAnalyticsOutline,
  IoBusinessOutline,
  IoChatboxEllipsesOutline,
  IoCheckmarkCircleOutline,
  IoFileTrayFullOutline,
  IoFingerPrintOutline,
  IoGridOutline,
  IoLogoDiscord,
  IoMegaphoneOutline,
  IoPeopleOutline,
  IoPersonAddOutline,
  IoPlanetOutline,
  IoPulseOutline,
  IoSettingsOutline,
  IoShareSocialOutline,
  IoShieldCheckmarkOutline,
  IoTimeOutline,
} from 'react-icons/io5';
import navigation from './navigation.json';

export type RouteItem = {
  name: string;
  href: string;
  icon: IconType;
  /**
   * Extra terms the command palette matches on, beyond the route name and its
   * group label. Synonyms only — never a phrase that claims what a page does.
   */
  keywords?: string;
  /** One-line description shown under the name in the command palette. */
  description?: string;
};

export type RouteGroup = {
  label: string;
  routes: RouteItem[];
};

const icons = {
  IoAnalyticsOutline,
  IoBusinessOutline,
  IoChatboxEllipsesOutline,
  IoCheckmarkCircleOutline,
  IoFileTrayFullOutline,
  IoFingerPrintOutline,
  IoGridOutline,
  IoLogoDiscord,
  IoMegaphoneOutline,
  IoPeopleOutline,
  IoPersonAddOutline,
  IoPlanetOutline,
  IoPulseOutline,
  IoSettingsOutline,
  IoShareSocialOutline,
  IoShieldCheckmarkOutline,
  IoTimeOutline,
} satisfies Record<string, IconType>;

function resolveIcon(id: string): IconType {
  if (!Object.hasOwn(icons, id)) throw new Error('Unknown navigation icon');
  return icons[id as keyof typeof icons];
}

export const ROUTE_GROUPS: RouteGroup[] = navigation.groups.map(({ label, routes }) => ({
  label,
  routes: routes.map((route) => ({ ...route, icon: resolveIcon(route.icon) })),
}));

export type NavRoute = RouteItem & { group: string };

/** Every sidebar destination, flattened, each carrying its group label. */
export const NAV_ROUTES: NavRoute[] = ROUTE_GROUPS.flatMap((group) =>
  group.routes.map((route) => ({ ...route, group: group.label }))
);

function matchingSection(pathname: string) {
  return navigation.sections.find(
    ({ prefix }) => pathname === prefix || pathname.startsWith(`${prefix}/`)
  );
}

export function resolveTitle(pathname: string): string {
  return matchingSection(pathname)?.title ?? 'Overview';
}

export function activeHref(pathname: string): string | undefined {
  const section = matchingSection(pathname);
  if (section?.exact && pathname !== section.prefix) return undefined;
  return section?.href;
}
