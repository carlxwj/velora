//! What the "What's New" window (`ui::whats_new`) says about this version.
//!
//! Rewritten for every release, betas too, in the commit that raises the
//! version (a test fails until it is). Keep it short: the three to six changes
//! people will notice, one plain sentence each. Everything else, and who made
//! it, belongs in the release notes on GitHub, which the window links to.
//!
//! The texts go through `i18n::tr`: with an entry in `i18n/<locale>.json` they
//! are shown in that language, and in English without one.

/// The headings of Discord's change logs, each in its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    New,
    Improved,
    #[allow(dead_code)] // (Not every release has one.)
    Fixed,
}

pub struct Section {
    pub kind: Kind,
    /// Each change: what it is, and a sentence about it.
    pub changes: &'static [(&'static str, &'static str)],
}

pub struct ReleaseNotes {
    /// The version they are for: with any other one running, nothing shows.
    pub version: &'static str,
    /// The release day: year, month, day.
    pub date: (i32, u32, u32),
    pub sections: &'static [Section],
}

pub const NOTES: ReleaseNotes = ReleaseNotes {
    version: "1.2.0",
    date: (2026, 12, 27),
    sections: &[
        Section {
            kind: Kind::New,
            changes: &[
                ("A new shop.", "Featured, Browse with filters, the Orbs Shop and game shops, with a preview that reacts to the pointer."),
                ("A page for each product.", "Click a card to try it on, see what a bundle contains and pick a colour."),
            ],
        },
        Section {
            kind: Kind::Improved,
            changes: &[
                ("Long friends lists are faster.", "With 3,000 friends, a frame takes 1.7 ms to prepare instead of 7.3."),
            ],
        },
        Section {
            kind: Kind::Fixed,
            changes: &[
                ("Quotes look right.", "Headings, lists and code keep their form inside a quote, and >>> works."),
                ("No more empty window.", "Opened while the screen was off, it gets a new window when the screen is back."),
            ],
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A new version comes with its own notes.
    #[test]
    fn they_are_this_versions() {
        assert_eq!(NOTES.version, env!("CARGO_PKG_VERSION"), "write what's new in this version in release_notes.rs");
        let (year, month, day) = NOTES.date;
        assert!(chrono::NaiveDate::from_ymd_opt(year, month, day).is_some());
    }

    #[test]
    fn they_stay_short() {
        let changes = || NOTES.sections.iter().flat_map(|s| s.changes);
        assert!((1..=7).contains(&changes().count()), "only the most important changes");
        for (what, about) in changes() {
            assert!(!what.is_empty() && what.len() <= 50, "{what}");
            assert!(about.len() <= 120, "{about}");
        }
    }
}
