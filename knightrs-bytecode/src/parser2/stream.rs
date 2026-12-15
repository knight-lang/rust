use crate::parser2::{ParseError, ParseErrorKind};
use crate::span::{Lineno, ProgramSource, Span};
use crate::strings::{Character, Chars, KnStr};

/// A Stream represents a piece of raw characters for a source program.
///
/// Streams create [`Character`]s and [`KnStr`]s via their native "iteration"
/// functions. These have the same [`Encoding`] as the initial raw string that
/// waas passed into the constructor.
#[derive(Debug, Clone)]
pub struct Stream<'src, 'path> {
	chars: Chars<'src>,
	source: ProgramSource<'path>,
	lineno: Lineno,
}

impl<'src, 'path> Stream<'src, 'path> {
	/// Creates a new `Stream`.
	#[must_use]
	pub fn new(raw: &'src KnStr, source: ProgramSource<'path>) -> Self {
		Self { chars: raw.chars(), source, lineno: Lineno::new(1).unwrap() }
	}

	/// Gets the current span for the stream
	#[must_use]
	pub fn span(&self) -> Span<'path> {
		Span::new(self.source, self.lineno)
	}

	/// Gets the remainder of the source string
	#[must_use]
	pub fn remainder(&self) -> &'src KnStr {
		self.chars.as_knstr()
	}

	/// Helper method to create a [`ParseError`] at the current span.
	#[must_use]
	pub fn error(&self, kind: ParseErrorKind) -> ParseError<'path> {
		kind.error(self.span())
	}

	/// Looks at the next [`Character`] in the stream without consuming it.
	#[must_use]
	pub fn peek(&self) -> Option<Character> {
		self.chars.peek()
	}

	/// Gets, and advances past, the next character if `cond` matches.
	pub fn advance_if<F>(&mut self, cond: F) -> Option<Character>
	where
		F: AdvanceIfCondition,
	{
		if self.peek().is_none_or(|c| !cond.should_advance(c)) {
			return None;
		}

		let head = self.chars.next().unwrap();

		if head == '\n' {
			self.lineno = self.lineno.checked_add(1).expect("too many lines in source code!");
		}

		Some(head)
	}

	/// Advance unequivocally.
	pub fn advance(&mut self) -> Option<Character> {
		self.advance_if(|_| true)
	}

	/// Takes characters from while `func` returns true. `None` is returned if nothing was parsed.
	pub fn take_while<F>(&mut self, mut func: F) -> Option<&'src KnStr>
	where
		F: FnMut(Character) -> bool,
	{
		let start = self.remainder();

		while self.peek().is_some_and(&mut func) {
			self.advance();
		}

		let end_len = self.chars.as_knstr().len();
		if start.len() == end_len {
			return None;
		}

		Some(start.get(..start.len() - end_len).unwrap())
	}

	/// Checks to see if the stream starts with the given string
	pub fn starts_with(&self, src: impl AsRef<str>) -> bool {
		self.remainder().as_str().starts_with(src.as_ref())
	}
}

/// Helper trait for [`Stream::advance_if`].
pub trait AdvanceIfCondition {
	/// Checks to see whether we should advance past `character`.
	fn should_advance(self, character: Character) -> bool;
}

impl<T: FnOnce(Character) -> bool> AdvanceIfCondition for T {
	fn should_advance(self, character: Character) -> bool {
		self(character)
	}
}

impl AdvanceIfCondition for Character {
	fn should_advance(self, character: Character) -> bool {
		self == character
	}
}

impl AdvanceIfCondition for char {
	fn should_advance(self, character: Character) -> bool {
		character == self
	}
}

// pub struct Parser<'env, 'src, 'path, 'gc> {
// 	env: &'env mut Environment<'gc>,
// 	filename: ProgramSource<'path>,
// 	source: &'src str, // can't use `KnStr` b/c it has a length limit.
// 	compiler: Compiler<'src, 'path, 'gc>,
// 	lineno: usize,
// 	#[cfg(feature = "compliance")]
// 	expr_depth: usize,

// 	// Start is loop begin, vec is those to jump to loop end
// 	loops: Vec<(JumpIndex, Vec<DeferredJump>)>,
// }
