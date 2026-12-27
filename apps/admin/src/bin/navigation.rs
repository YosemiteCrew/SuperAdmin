use serde::Serialize;

#[derive(Serialize)]
struct Group {
    label: &'static str,
    routes: &'static [Route],
}

#[derive(Serialize)]
struct Route {
    name: &'static str,
    href: &'static str,
    icon: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    description: Option<&'static str>,
    keywords: &'static str,
}

const GROUPS: &[Group] = &[
    Group {
        label: "Overview",
        routes: &[Route {
            name: "Dashboard",
            href: "/dashboard",
            icon: "IoGridOutline",
            description: Some("Stats overview, recent signups"),
            keywords: "overview home stats signups",
        }],
    },
    Group {
        label: "People & access",
        routes: &[
            Route {
                name: "Users",
                href: "/users",
                icon: "IoPeopleOutline",
                description: Some("Browse all users, search by email, paginate"),
                keywords: "people accounts members search list",
            },
            Route {
                name: "Approvals",
                href: "/approvals",
                icon: "IoCheckmarkCircleOutline",
                description: None,
                keywords: "approve review queue pending",
            },
            Route {
                name: "Organizations",
                href: "/organizations",
                icon: "IoBusinessOutline",
                description: Some("Manage tenants and organizations"),
                keywords: "orgs tenants companies workspaces clinics",
            },
            Route {
                name: "Invites",
                href: "/invites",
                icon: "IoPersonAddOutline",
                description: None,
                keywords: "invitations invite onboarding",
            },
            Route {
                name: "Admins",
                href: "/admins",
                icon: "IoShieldCheckmarkOutline",
                description: None,
                keywords: "administrators staff roles permissions",
            },
        ],
    },
    Group {
        label: "CRM",
        routes: &[
            Route {
                name: "Campaigns",
                href: "/crm",
                icon: "IoMegaphoneOutline",
                description: None,
                keywords: "marketing outreach newsletter",
            },
            Route {
                name: "Requests",
                href: "/crm/requests",
                icon: "IoChatboxEllipsesOutline",
                description: None,
                keywords: "contact enquiries messages leads",
            },
            Route {
                name: "Discord",
                href: "/crm/discord",
                icon: "IoLogoDiscord",
                description: None,
                keywords: "community chat server",
            },
            Route {
                name: "Social",
                href: "/social",
                icon: "IoShareSocialOutline",
                description: None,
                keywords: "posts publishing instagram reels",
            },
        ],
    },
    Group {
        label: "Privacy",
        routes: &[
            Route {
                name: "Consent",
                href: "/consent",
                icon: "IoFingerPrintOutline",
                description: None,
                keywords: "gdpr permissions opt-in subjects",
            },
            Route {
                name: "Data requests",
                href: "/privacy/requests",
                icon: "IoFileTrayFullOutline",
                description: None,
                keywords: "gdpr dsar subject access erasure",
            },
        ],
    },
    Group {
        label: "Insights",
        routes: &[
            Route {
                name: "Analytics",
                href: "/analytics",
                icon: "IoAnalyticsOutline",
                description: Some("Reports, metrics and trends"),
                keywords: "metrics reports insights dashboards trends",
            },
            Route {
                name: "Audit log",
                href: "/audit",
                icon: "IoTimeOutline",
                description: None,
                keywords: "events history trail activity",
            },
            Route {
                name: "Health",
                href: "/health",
                icon: "IoPulseOutline",
                description: None,
                keywords: "status uptime checks diagnostics",
            },
        ],
    },
    Group {
        label: "Platform",
        routes: &[Route {
            name: "Federation",
            href: "/ap",
            icon: "IoPlanetOutline",
            description: None,
            keywords: "activitypub fediverse actors",
        }],
    },
    Group {
        label: "Account",
        routes: &[Route {
            name: "Settings",
            href: "/settings",
            icon: "IoSettingsOutline",
            description: Some("Account and admin configuration"),
            keywords: "preferences configuration account admin",
        }],
    },
];

#[derive(Serialize)]
struct Item {
    id: String,
    badge: &'static str,
    title: String,
    subtitle: &'static str,
    keywords: String,
    href: &'static str,
    #[serde(rename = "isQuick", skip_serializing_if = "Option::is_none")]
    quick: Option<bool>,
}

#[derive(Serialize)]
struct Page {
    item: Item,
    haystack: String,
}

impl Page {
    fn new(badge: &'static str, route: &Route) -> Self {
        let item = Item {
            id: format!("page:{}", &route.href[1..]),
            badge,
            title: route.name.into(),
            subtitle: route.description.unwrap_or_default(),
            keywords: format!("{} {badge}", route.keywords).trim().into(),
            href: route.href,
            quick: None,
        };
        let haystack = format!("{} {} {}", item.title, item.subtitle, item.keywords).to_lowercase();
        Self { item, haystack }
    }

    fn shortcut(&self) -> Item {
        let item = &self.item;
        Item {
            id: format!("quick:{}", item.href),
            badge: item.badge,
            title: format!("Open {}", item.title),
            subtitle: "",
            keywords: item.title.clone(),
            href: item.href,
            quick: Some(true),
        }
    }
}

#[derive(Serialize)]
struct Section {
    prefix: &'static str,
    title: &'static str,
    href: &'static str,
    exact: bool,
}

fn sections() -> Vec<Section> {
    let mut result = Vec::new();
    for route in GROUPS.iter().flat_map(|group| group.routes) {
        let section = Section {
            prefix: route.href,
            title: match route.href {
                "/crm/requests" => "Contact requests",
                _ => route.name,
            },
            href: route.href,
            exact: route.href == "/dashboard",
        };
        result.push(section);
        if route.href == "/crm" {
            result.push(Section {
                prefix: "/crm/compose",
                title: "New campaign",
                href: route.href,
                exact: false,
            });
        }
    }
    result.sort_by_key(|section| std::cmp::Reverse(section.prefix.len()));
    result
}

#[derive(Serialize)]
struct Navigation {
    groups: &'static [Group],
    pages: Vec<Page>,
    shortcuts: Vec<Item>,
    sections: Vec<Section>,
}

fn navigation() -> Navigation {
    let pages: Vec<_> = GROUPS
        .iter()
        .flat_map(|group| {
            group
                .routes
                .iter()
                .map(|route| Page::new(group.label, route))
        })
        .collect();
    let shortcuts = [
        "/dashboard",
        "/users",
        "/organizations",
        "/analytics",
        "/settings",
    ]
    .into_iter()
    .filter_map(|href| pages.iter().find(|page| page.item.href == href))
    .map(Page::shortcut)
    .collect();
    Navigation {
        groups: GROUPS,
        pages,
        shortcuts,
        sections: sections(),
    }
}

fn main() -> serde_json::Result<()> {
    println!("{}", serde_json::to_string(&navigation())?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn routes() -> impl Iterator<Item = &'static Route> {
        GROUPS.iter().flat_map(|group| group.routes)
    }

    #[test]
    fn projection_is_current() {
        let checked: serde_json::Value =
            serde_json::from_str(include_str!("../app/ui/layout/navigation.json")).unwrap();
        assert_eq!(checked, serde_json::to_value(navigation()).unwrap());
    }

    #[test]
    fn distinct_keys() {
        let mut labels = HashSet::new();
        let mut paths = HashSet::new();
        for group in GROUPS {
            assert!(labels.insert(group.label));
            for route in group.routes {
                assert!(paths.insert(route.href));
            }
        }
    }

    #[test]
    fn sidebar_and_palette_order() {
        let groups = GROUPS
            .iter()
            .map(|g| (g.label, g.routes.len()))
            .collect::<Vec<_>>();
        assert_eq!(
            groups,
            [
                ("Overview", 1),
                ("People & access", 5),
                ("CRM", 4),
                ("Privacy", 2),
                ("Insights", 3),
                ("Platform", 1),
                ("Account", 1)
            ]
        );
        let paths = routes().map(|r| r.href).collect::<Vec<_>>();
        assert_eq!(
            paths,
            [
                "/dashboard",
                "/users",
                "/approvals",
                "/organizations",
                "/invites",
                "/admins",
                "/crm",
                "/crm/requests",
                "/crm/discord",
                "/social",
                "/consent",
                "/privacy/requests",
                "/analytics",
                "/audit",
                "/health",
                "/ap",
                "/settings"
            ]
        );
    }

    #[test]
    fn palette_fields() {
        for route in routes() {
            let item = serde_json::to_value(route).unwrap();
            assert_eq!(
                item.get("description").is_some(),
                matches!(
                    route.href,
                    "/dashboard" | "/users" | "/organizations" | "/analytics" | "/settings"
                )
            );
            assert!(!route.keywords.is_empty());
        }
        let privacy = routes()
            .filter(|r| r.keywords.split_whitespace().any(|k| k == "gdpr"))
            .map(|r| r.name)
            .collect::<Vec<_>>();
        assert_eq!(privacy, ["Consent", "Data requests"]);
    }

    #[test]
    fn icon_identifiers() {
        let icons = routes().map(|r| r.icon).collect::<Vec<_>>();
        assert_eq!(
            icons,
            [
                "IoGridOutline",
                "IoPeopleOutline",
                "IoCheckmarkCircleOutline",
                "IoBusinessOutline",
                "IoPersonAddOutline",
                "IoShieldCheckmarkOutline",
                "IoMegaphoneOutline",
                "IoChatboxEllipsesOutline",
                "IoLogoDiscord",
                "IoShareSocialOutline",
                "IoFingerPrintOutline",
                "IoFileTrayFullOutline",
                "IoAnalyticsOutline",
                "IoTimeOutline",
                "IoPulseOutline",
                "IoPlanetOutline",
                "IoSettingsOutline"
            ]
        );
    }

    #[test]
    fn search_records_follow_routes() {
        let nav = navigation();
        assert_eq!(nav.pages.len(), routes().count());
        for (page, route) in nav.pages.iter().zip(routes()) {
            let item = &page.item;
            assert_eq!(
                item.id,
                format!("page:{}", route.href.strip_prefix('/').unwrap())
            );
            assert_eq!(item.href, route.href);
            assert_eq!(item.title, route.name);
            assert_eq!(item.subtitle, route.description.unwrap_or(""));
            assert_eq!(item.keywords, format!("{} {}", route.keywords, item.badge));
            assert!(serde_json::to_value(item).unwrap().get("isQuick").is_none());
        }
        assert_eq!(
            nav.pages[0].haystack,
            "dashboard stats overview, recent signups overview home stats signups overview"
        );
        assert_eq!(
            nav.pages[2].haystack,
            "approvals  approve review queue pending people & access"
        );
    }

    #[test]
    fn children_precede_their_parents() {
        let nav = navigation();
        let mut seen = HashSet::new();
        for section in nav.sections {
            for (slash, _) in section.prefix.match_indices('/').skip(1) {
                assert!(!seen.contains(&section.prefix[..slash]));
            }
            assert!(seen.insert(section.prefix));
        }
        assert_eq!(seen.len(), routes().count() + 1);
    }

    #[test]
    fn headings_and_sidebar_ownership() {
        let nav = navigation();
        let find = |path: &str| nav.sections.iter().find(|s| s.prefix == path).unwrap();
        for route in routes() {
            let section = find(route.href);
            assert_eq!(section.href, route.href);
            assert_eq!(section.exact, route.href == "/dashboard");
            let expected = if route.href == "/crm/requests" {
                "Contact requests"
            } else {
                route.name
            };
            assert_eq!(section.title, expected);
        }
        let compose = find("/crm/compose");
        assert_eq!(compose.title, "New campaign");
        assert_eq!(compose.href, "/crm");
        assert!(!compose.exact);
    }

    #[test]
    fn ordered_shortcuts() {
        let nav = navigation();
        let links: Vec<_> = nav.shortcuts.iter().map(|item| item.href).collect();
        assert_eq!(
            links,
            [
                "/dashboard",
                "/users",
                "/organizations",
                "/analytics",
                "/settings"
            ]
        );
        for item in nav.shortcuts {
            let page = &nav
                .pages
                .iter()
                .find(|page| page.item.href == item.href)
                .unwrap()
                .item;
            assert_eq!(item.badge, page.badge);
            assert_eq!(item.id, format!("quick:{}", item.href));
            assert_eq!(item.title, format!("Open {}", page.title));
            assert!(item.subtitle.is_empty());
            assert_eq!(item.keywords, page.title);
            assert_eq!(item.quick, Some(true));
        }
    }
}
