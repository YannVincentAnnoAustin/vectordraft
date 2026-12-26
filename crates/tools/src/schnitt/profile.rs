//! What a line of a pattern is for. A path keeps the line profile it was given as object data, so
//! that the tools know its role whatever it looks like. How the profiles look, and which there are,
//! is kept by the app and not in the document.

use vectorcraft_doc::Node;

use super::bridge::{data, set_data};

/// The object data in which a path has the profile it was given: its [`Role`], and after a colon
/// the name of one that is not built in.
pub const PROFILE: &str = "schnitt-linienprofil";

/// What a line does in a draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// It bounds pieces.
    Main,
    /// A help for drawing: it bounds nothing.
    Construction,
    /// Drawn to cut along: it bounds nothing either. Not the cutting line around a seam allowance,
    /// which is [`super::bridge::CUTTING`].
    Cut,
}

impl Role {
    pub const ALL: [Self; 3] = [Self::Main, Self::Construction, Self::Cut];

    pub fn key(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Construction => "construction",
            Self::Cut => "cut",
        }
    }

    pub fn named(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.key() == key)
    }
}

/// The profile `n` was given: its role, and its name unless it is a built-in one.
pub fn profile_of(n: &Node) -> Option<(Role, Option<&str>)> {
    let text = data(n, PROFILE)?;
    let (role, name) = text.split_once(':').map_or((text, None), |(role, name)| (role, Some(name)));
    Some((Role::named(role)?, name))
}

/// Give `n` the profile, or take it away.
pub fn note(n: &mut Node, profile: Option<(Role, Option<&str>)>) {
    let text = |(role, name): (Role, Option<&str>)| name.map_or_else(|| role.key().to_owned(), |name| format!("{}:{name}", role.key()));
    set_data(n, PROFILE, profile.map(text));
}

/// Is `n` drawn dashed, as construction lines are?
fn dashed(n: &Node) -> bool {
    n.appearance.stroke().is_some_and(|s| s.dash.is_some())
}

/// What `n` does in a draft: its profile tells, and without one its dashes.
pub fn role_of(n: &Node) -> Role {
    let drawn = || if dashed(n) { Role::Construction } else { Role::Main };
    profile_of(n).map_or_else(drawn, |(role, _)| role)
}

/// Was `n` given a profile whose lines bound nothing?
pub fn never_bounds(n: &Node) -> bool {
    profile_of(n).is_some_and(|(role, _)| role != Role::Main)
}
