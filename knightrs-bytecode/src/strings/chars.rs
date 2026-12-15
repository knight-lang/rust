use crate::strings::{Character, KnStr};

/// An iterator over [`Character`]s from a [`KnStr`].
#[derive(Debug, Clone)]
#[must_use]
pub struct Chars<'a>(std::str::Chars<'a>);

impl Iterator for Chars<'_> {
	type Item = Character;

	fn next(&mut self) -> Option<Self::Item> {
		// COMPLIANCE: Only comes from a compliant `KnStr`
		self.0.next().map(Character::new_unvalidated)
	}
}

impl<'a> Chars<'a> {
	pub(super) fn new(knstr: &'a KnStr) -> Self {
		Self(knstr.as_str().chars())
	}

	/// Returns the remainder of the [`KnStr`].
	pub fn as_knstr(&self) -> &'a KnStr {
		// COMPLIANCE: Only comes from a complaint `KnStr`, and is a substring
		// of it, so it's still compliant.
		KnStr::new_unvalidated(self.0.as_str())
	}

	/// Looks at the next [`Character`] without consuming it
	pub fn peek(&self) -> Option<Character> {
		self.as_knstr().chars().next()
	}
}
