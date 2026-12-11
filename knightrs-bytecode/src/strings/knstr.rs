use crate::options::Options;
use crate::strings::Character;
use std::fmt::{self, Debug, Display, Formatter};

/// [`KnStr`] represents a slice of a Knight string, akin to rust's [`str`].
///
/// This struct exists as the implementation supports multiple different [`Encoding`]s, as well as
/// compliance checking on the length of the string. Thus, each [`KnStr`] that's constructed is
/// a valid knight string given the options that were passed to it in [`KnStr::new`].
///
/// Note however, that `KnStr`s do *not* carry their [`Encoding`] around with them for efficiency
/// reasons (no need to, as every program only uses a single encoding): Thus, any time a new `KnStr`
/// needs to be constructed, an encoding must be supplied.
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct KnStr(str);

impl Display for KnStr {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Display::fmt(&self.0, f)
	}
}

impl Debug for KnStr {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Debug::fmt(&self.0, f)
	}
}

impl Default for &KnStr {
	fn default() -> Self {
		&KnStr::new_unvalidated("")
	}
}

/// An error returned from [`KnStr::new`], indicating a problem with creating a string.
///
/// Note that unless `compliance` or `extension`s are enabled, this is empty.
#[derive(Error, Debug)]
pub enum StringError {
	/// Indicates a string was larger than [`KnStr::COMPLIANCE_MAX_LEN`]
	#[cfg(feature = "compliance")]
	#[error("string is too large ({0} > {len})", len = KnStr::COMPLIANCE_MAX_LEN)]
	LengthTooLong(usize),

	/// Indicates a character within a string wasn't valid.
	#[cfg(any(feature = "compliance", feature = "extensions"))]
	#[error("{0}")]
	EncodingError(#[from] super::EncodingError),
}

impl KnStr {
	/// The maximum length a string can be when compliance checking is enabled.
	pub const COMPLIANCE_MAX_LEN: usize = i32::MAX as usize;

	/// Creates a new [`KnStr`], and validates that it's valid for the given program [`Options`].
	///
	/// # Errors
	/// If [`check_container_length`](crate::options::Compliance::check_container_length) is enabled,
	/// and the length of `source` is larger than [`COMPLIANCE_MAX_LEN`](Self::COMPLIANCE_MAX_LEN),
	/// an [`StringError::LengthTooLong`] is returned.
	///
	/// Additionally, if [`Encoding::validate`] fails, an [`StringError::EncodingError`] is returned.
	#[cfg_attr(not(any(feature = "compliance", feature = "extensions")), inline)]
	pub fn new<'a>(source: &'a str, opts: &Options) -> Result<&'a Self, StringError> {
		#[cfg(feature = "compliance")]
		{
			if opts.compliance.check_container_length && Self::COMPLIANCE_MAX_LEN < source.len() {
				return Err(StringError::LengthTooLong(source.len()));
			}

			opts.encoding.validate(source)?;
		}

		#[cfg(not(feature = "compliance"))]
		let _ = opts;

		// COMPLIANCE: We just checked for compliance above
		Ok(Self::new_unvalidated(source))
	}

	/// Creates a new [`KnStr`] without doing any forms of validation.
	///
	/// # Compliance
	/// While it's not "undefined behaviour" to construct [`KnStr`]s without validating `source`,
	/// passing in strings which aren't compliant can cause other compliance-related issues not to be
	/// flagged.
	///
	/// Thus, callers should take great care to ensure that the `source` that's passed in is valid
	/// for whatever [`Encoding`] is being used by the program, and if length checking is enabled,
	/// shouldn't exceed [`KnStr::COMPLIANCE_MAX_LEN`].
	#[inline]
	#[must_use]
	pub const fn new_unvalidated(source: &str) -> &Self {
		// SAFETY: `KnStr`s are `#[repr(transparent)]` around `str`s
		unsafe { &*(source as *const str as *const Self) }
	}

	/// Returns the underlying `str`.
	#[inline]
	#[must_use]
	pub const fn as_str(&self) -> &str {
		&self.0
	}

	/// Returns whether this string is empty.
	#[inline]
	#[must_use]
	pub const fn is_empty(&self) -> bool {
		self.0.is_empty()
	}

	/// Returns the length of this string, in bytes.
	#[inline]
	#[must_use]
	pub const fn len(&self) -> usize {
		self.0.len()
	}

	/// Returns a subslice of the `KnStr`, or `None` if the range is out of bounds.
	#[must_use]
	pub fn get(&self, range: impl std::slice::SliceIndex<str, Output = str>) -> Option<&Self> {
		// COMPLIANCE: We're getting a substr of a valid KnStr, so we know it must contain valid chars
		// and be the correct length.
		self.0.get(range).map(Self::new_unvalidated)
	}

	/// Gets an iterate over [`chars`]s.
	#[must_use]
	pub fn chars(&self) -> Chars<'_> {
		Chars(self.0.chars())
	}
}

/// An iterator over [`Character`]s from a [`KnStr`].
#[derive(Debug, Clone)]
pub struct Chars<'a>(std::str::Chars<'a>);

impl Iterator for Chars<'_> {
	type Item = Character;

	fn next(&mut self) -> Option<Self::Item> {
		// COMPLIANCE: Only comes from a compliant `KnStr`
		self.0.next().map(Character::new_unvalidated)
	}
}

impl<'a> Chars<'a> {
	/// Returns the remainder of the [`KnStr`].
	pub fn as_knstr(&self) -> &'a KnStr {
		// COMPLIANCE: Only comes from a complaint `KnStr`, and is a substring
		// of it, so it's still compliant.
		KnStr::new_unvalidated(self.0.as_str())
	}
}
