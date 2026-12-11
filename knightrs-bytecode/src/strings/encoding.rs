use std::fmt::{self, Display, Formatter};

/// The encodings that this Knight implementation supports.
///
/// For optimizations and implementation convenience (comparing encodings is hard, and no Knight
/// program would "mix-and-match" them), [`KnStr`](super::KnStr) do not actually store their
/// encoding. Instead, all operations that potentially could create new knight strings need to also
/// pass around an encoding.
///
/// Encoding defaults to [`Encoding::Utf8`] as an extension. However, `Knight` and `Ascii` can be
/// used with extensions
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum Encoding {
	/// Supports all UTF-8 based strings.
	#[default]
	Utf8,

	/// Only the strict Knight subset is valid.
	///
	/// Put more precisely, this is exactly `\t`, `\n`, `\r`, and `' '..='~'`.
	#[cfg(feature = "compliance")]
	Knight,

	/// Only ASCII-based strings are valid; any other UTF-8 string is invalid.
	///
	/// This is supplied as a convenience to make checking feature parity with other implementations
	/// easier that only support ascii encodings.
	#[cfg(feature = "extensions")]
	Ascii,
}

/// An error returned from [`Encoding::validate`] which indicates that a `char` in a string was
/// not valid in an encoding.
#[derive(Debug, PartialEq, Eq)]
pub struct EncodingError {
	/// The encoding being used
	pub encoding: Encoding,

	/// The position (in bytes) that the error occurred at
	pub position: usize,

	/// The invalid character
	pub character: char,
}

impl std::error::Error for EncodingError {}
impl Display for EncodingError {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		write!(
			f,
			"encoding error: character {:?} at offset {} isn't valid in {:?} encoding",
			self.character, self.position, self.encoding
		)
	}
}

impl Encoding {
	/// Returns whether a `char` is valid in the encoding.
	#[must_use]
	pub const fn is_char_valid(self, character: char) -> bool {
		match self {
			Self::Utf8 => {
				let _ = character; // for if neither compliance or extensions are enabled.
				true
			}

			#[cfg(feature = "compliance")]
			Self::Knight => matches!(character, '\r' | '\n' | '\t' | ' '..='~'),

			#[cfg(feature = "extensions")]
			Self::Ascii => character.is_ascii(),
		}
	}

	/// Validate checks to see if `source` only contains valid bytes within the encoding.
	///
	/// Note that this doesn't check for the length of the `source`, which is also required by Knight
	/// compliance.
	#[cfg_attr(not(feature = "compliance"), inline)] // inline it when it can never fail.
	pub const fn validate(self, source: &str) -> Result<(), EncodingError> {
		#[cfg(any(feature = "compliance", feature = "extensions"))]
		const fn check_src_bytes(encoding: Encoding, source: &str) -> Result<(), EncodingError> {
			let mut position = 0;
			let bytes = source.as_bytes();

			// Gotta do it this way b/c we're in a const function
			while position < bytes.len() {
				let character = bytes[position] as char;

				if !encoding.is_char_valid(character) {
					return Err(EncodingError { encoding, position, character });
				}

				position += 1;
			}

			Ok(())
		}

		match self {
			// All `str`s are valid utf8, so nothign to check
			Self::Utf8 => {
				let _ = source;
				Ok(())
			}

			// Ascii and Knight though, have to check
			#[cfg(feature = "extensions")]
			Self::Ascii => check_src_bytes(self, source),

			#[cfg(feature = "compliance")]
			Self::Knight => check_src_bytes(self, source),
		}
	}
}
