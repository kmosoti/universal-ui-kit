//! The typed shape of one inventory entry.
//!
//! The colour and motion pages read their semantics straight out of
//! `tokens.json`, because a token *is* its own record. A part is not: a panel,
//! a filter chip or a paint op has no entry in the token document, and its
//! semantics have to be written down somewhere. This is that somewhere, and it
//! is a type rather than prose, so the two fields that can go stale,
//! [`Spec::built_from`] and [`Spec::seen_in`], are checkable.
//!
//! Those two fields are what make the library a reference rather than a
//! catalogue. `built_from` names the tokens a part consumes, so a reader can
//! go from a part back to the values that colour it. `seen_in` names the route
//! paths that use it, so a reader can go from a part forward to a composite
//! using it for real. Both are asserted against their sources in
//! `crates/ui-dioxus/src/library/tests.rs`; a part that claims a token or a
//! route that does not exist fails the build's test gate.

/// One entry in an inventory of parts.
///
/// Every field is `'static`: the inventory is a compile-time table, not
/// something assembled per render, so a library page allocates nothing to
/// describe itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    /// What the part is called. For a DOM primitive this is its class name;
    /// for a scene part it is the `Op` variant or the composite's own name for
    /// the mark.
    pub name: &'static str,
    /// One line: what job the part does, in the same register as a token's
    /// `role`. Not what it looks like.
    pub role: &'static str,
    /// When to reach for it.
    pub uses: &'static [&'static str],
    /// When not to. A part with no `avoid` line has not been thought about;
    /// the tests require this to be non-empty.
    pub avoid: &'static [&'static str],
    /// Token names this part consumes, as they appear in `tokens.json`.
    /// Checked against the token document.
    pub built_from: &'static [&'static str],
    /// Route paths where the part is used for real. Checked against
    /// `ROUTES`. A part that is used nowhere is a part the kit does not need.
    pub seen_in: &'static [&'static str],
}

impl Spec {
    /// Whether this entry has been described rather than merely listed.
    ///
    /// A `Spec` can be constructed with empty slices, because the type cannot
    /// forbid it, so the completeness rule lives here and is asserted over
    /// every inventory rather than being left to a reviewer's eye.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        !self.name.is_empty()
            && !self.role.is_empty()
            && !self.uses.is_empty()
            && !self.avoid.is_empty()
            && !self.built_from.is_empty()
            && !self.seen_in.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: Spec = Spec {
        name: "panel",
        role: "The lifted surface every grouped thing sits on.",
        uses: &["grouping related controls"],
        avoid: &["nesting three deep. The lift stops reading"],
        built_from: &["surface-1", "line"],
        seen_in: &["/resume"],
    };

    #[test]
    fn a_described_spec_is_complete() {
        assert!(SAMPLE.is_complete());
    }

    #[test]
    fn a_listed_but_undescribed_spec_is_not() {
        let bare = Spec {
            avoid: &[],
            ..SAMPLE
        };
        assert!(!bare.is_complete(), "an empty avoid list is not a decision");
    }
}
