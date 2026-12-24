//! The site manifest: pages, navigation, footer and page metadata.

use spodeian_site::manifest::{
    Brand, Link, LinkGroup, Nav, Notice, NoticeKind, PageDef, SiteKind, SiteManifest, page,
};
use spodeian_tokens::ThemeMode;

const PAGES: &[PageDef] = &[
    page(
        "home",
        "/",
        "Revisited IPIP-NEO personality assessment",
        "A 221-item personality assessment built on Taxonomic Graph Analysis. Your answers stay in your browser.",
    )
    .label("Home")
    .sitemap("1.0"),
    page(
        "assessment",
        "/assessment",
        "Assessment",
        "Rate how accurately each statement describes you. Answers save as you go and stay on your device.",
    )
    .nav(Nav::Primary)
    .sitemap("0.8"),
    page(
        "results",
        "/results",
        "Results",
        "Your scores for 3 meta-traits, 6 traits and 28 facets, with exports and saved snapshots.",
    )
    .nav(Nav::Primary)
    .sitemap("0.5"),
    page(
        "about",
        "/about",
        "About the assessment",
        "How the TGA framework scores your answers, its limitations, keyboard shortcuts and sources.",
    )
    .label("About")
    .nav(Nav::Primary)
    .sitemap("0.5"),
    page(
        "privacy",
        "/privacy",
        "Privacy",
        "Answers and scores never leave your device. What is stored in your browser and how to remove it.",
    )
    .nav(Nav::FooterOnly)
    .sitemap("0.3"),
    page(
        "404",
        "/404",
        "Page not found",
        "There is no page at this address. Go to the home page to start or resume the assessment.",
    ),
];

/// The Revisited IPIP-NEO site.
pub static SITE: SiteManifest = SiteManifest {
    // The same id as the store, so that preference and cache names match the app.
    id: crate::STORE_ID,
    brand: Brand {
        name: "Revisited IPIP-NEO",
        tagline: "Personality assessment built on Taxonomic Graph Analysis",
        ..Brand::EMPTY
    },
    base_url: "https://ipip-neo.spodeian.trade",
    pages: PAGES,
    footer: &[LinkGroup {
        title: "Sources",
        links: &[
            Link {
                label: "Research paper",
                href: "https://doi.org/10.1177/08902070251352590",
            },
            Link {
                label: "Open Science Framework",
                href: "https://osf.io/hwpa9",
            },
            Link {
                label: "Source code",
                href: "https://github.com/Spodeian/Revisited-IPIP-NEO",
            },
        ],
    }],
    notices: &[Notice {
        kind: NoticeKind::Scope,
        text: "For education and self-reflection. It is not a clinical or selection instrument.",
    }],
    kind: SiteKind::App,
    default_theme: ThemeMode::Dark,
    ..SiteManifest::DEFAULTS
};
const _: () = SITE.validate();
