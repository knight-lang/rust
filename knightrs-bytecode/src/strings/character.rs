use crate::strings::Encoding;
use std::fmt::{self, Display, Formatter};

/// Represents a single charcater in a [`KnStr`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Character(char);

impl Display for Character {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Display::fmt(&self.0, f)
	}
}

impl Character {
	/// Creates a new `Character`, returning `None` if the given `chr` is not valid in
	/// the encoding (cf [`Encoding::is_char_valid`]).
	#[must_use]
	pub const fn new(chr: char, encoding: &Encoding) -> Option<Self> {
		// no `bool::then_some` cause not const-stable.
		if encoding.is_char_valid(chr) {
			Some(Self(chr))
		} else {
			None
		}
	}

	/// Creates a new `Character` without confirming that `chr` is compliant.
	///
	/// # Compliance
	/// While it's not "undefined behaviour" to construct [`Character`]s without validating `chr`,
	/// passing in characters which aren't compliant can cause other compliance-related issues not to
	/// be flagged.
	///
	/// Thus, callers should take great care to ensure that the `chr` that's passed in is valid
	/// for whatever [`Encoding`] is being used by the program.
	#[must_use]
	pub const fn new_unvalidated(chr: char) -> Self {
		Self(chr)
	}

	/// Returns the underlying `char`
	#[must_use]
	pub fn inner(self) -> char {
		self.0
	}
}
