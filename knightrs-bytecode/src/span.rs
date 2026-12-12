use std::fmt::{self, Display, Formatter};
use std::num::NonZeroUsize;
use std::path::Path;

/// A line number. Since line numbering starts at `1`, it's non-zero.
pub type Lineno = NonZeroUsize;

/// A location within a Knight program, comprised of a source (file, expression, etc) and a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Span<'path> {
	source: ProgramSource<'path>,
	lineno: Lineno,
}

/// Whence a program originates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProgramSource<'path> {
	/// The program originates from a file.
	File(&'path Path),

	/// The program originates from the `-e` arg given on the command line.
	ExprFlag,

	/// The program originates from the `EVAL` extension
	#[cfg(feature = "extensions")]
	Eval,
}

impl<'path> Span<'path> {
	/// Creates a new [`Span`] for the the source and line number.
	#[must_use]
	pub const fn new(source: ProgramSource<'path>, lineno: Lineno) -> Self {
		Self { source, lineno }
	}

	/// The filename of this source location.
	#[must_use]
	pub const fn source(&self) -> ProgramSource<'path> {
		self.source
	}

	/// The line number for this source location/
	#[must_use]
	pub const fn lineno(&self) -> Lineno {
		self.lineno
	}
}

impl Display for Span<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		if f.alternate() {
			write!(f, "{:#}:{}", self.source, self.lineno)
		} else {
			write!(f, "{}:{}", self.source, self.lineno)
		}
	}
}

impl Display for ProgramSource<'_> {
	/// Prints out the program source.
	///
	/// Only the last component of file paths is printed, unless the alternate flag is provided.
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		match self {
			Self::File(path) if f.alternate() => write!(f, "{}", path.display()),
			Self::File(path) => {
				write!(f, "{}", path.file_name().unwrap_or(path.as_os_str()).display())
			}

			Self::ExprFlag => f.write_str("-e"),

			#[cfg(feature = "extensions")]
			Self::Eval => f.write_str("<eval>"),
		}
	}
}
