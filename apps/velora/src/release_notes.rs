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
    version: "1.3.0",
    date: (2026, 12, 29),
    sections: &[
        Section {
            kind: Kind::New,
            changes: &[
                ("Camera backgrounds are here.", "Blur what is behind you, or show a picture instead, on PCs that also have Discord's official app."),
                ("The shop moves.", "Banners play, and so do nameplates and profile effects when you point at them."),
                ("Voice messages without holding a button.", "Pick Record Voice Message in the + menu, then send or cancel."),
            ],
        },
        Section {
            kind: Kind::Improved,
            changes: &[
                ("Overlay settings are easier to find.", "They are grouped, and each game can have its own choice."),
            ],
        },
        Section {
            kind: Kind::Fixed,
            changes: &[
                ("White buttons are easier to read.", "Their dark text is no longer too bold."),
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
