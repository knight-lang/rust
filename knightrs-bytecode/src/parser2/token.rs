use crate::parser::{ParseErrorKind, VariableName};
use crate::parser2::{Result, Stream};
use crate::span::Span;
use crate::strings::KnStr;
use crate::value::{Boolean, Integer};
use crate::Options;

/// A token in Knight source code.
///
/// In normal Knight implementations, tokenizing is a bit overkill: Knight is designed such that you
/// always know exactly what to parse based on the next character. However, a few of the extensions
/// that this implementation supports are much cleaner if a code is parsed with a tokenizer, the
/// slight performance penalty is worth it.
#[derive(Debug, Clone)]
pub enum Token<'src> {
	/// An integer.
	Integer(Integer),

	/// A string; it does not contain the surrounding quotes.
	String(&'src KnStr),

	/// A variable.
	Variable(VariableName<'src>),

	/// The `TRUE` or `FALSE` constants.
	Boolean(Boolean),

	/// The `NULL` constant.
	Null,

	/// The `@` function (represents an empty list)
	EmptyList,

	/// The `(` parenthesis
	LeftParen,

	/// The `)` parenthesis
	RightParen,

	/// A builtin function.
	///
	/// It contains the full name that was parsed; the initial character can be fetched by just
	/// doing `.chars().next().unwrap()`.
	BuiltinFunction(&'src str),

	/// Represents an `XFOOBAR` extension function; the leading `X` is omitted.
	#[cfg(feature = "extensions")]
	ExtensionFunction(&'src str),
}

impl<'src> Token<'src> {
	/// Parses an integer from the input stream.
	pub fn parse_integer<'path>(
		stream: &mut Stream<'src, 'path>,
		opts: &Options,
	) -> Result<'path, Option<Self>> {
		let start = stream.span();

		let Some(digits) = stream.take_while(|c| c.is_ascii_digit()) else {
			return Ok(None);
		};

		Integer::parse_from_str(digits.as_str(), opts)
			.map_err(|_| ParseErrorKind::IntegerLiteralOverflow.error(start))
			.map(|int| Some(Self::Integer(int)))
	}

	#[cfg(feature = "extensions")]
	pub fn parse_float<'path>(_stream: &mut Stream<'src, 'path>) -> Result<'path, Option<Self>> {
		todo!();
	}

	/// Parses a string literal from the input stream.
	pub fn parse_string<'path>(
		stream: &mut Stream<'src, 'path>,
		opts: &Options,
	) -> Result<'path, Option<Self>> {
		let start = stream.span();

		let Some(quote) = stream.advance_if(|c| c == '\'' || c == '\"') else {
			return Ok(None);
		};

		// empty stings are allowed to exist
		let contents = stream.take_while(|c| c != quote).unwrap_or_default();

		if stream.advance_if(quote).is_none() {
			return Err(ParseErrorKind::MissingEndingQuote(*quote).error(start));
		}

		Ok(Some(Self::String(contents)))
	}

	/// Parses a variable from the input stream.
	pub fn parse_variable<'path>(
		stream: &mut Stream<'src, 'path>,
		opts: &Options,
	) -> Result<'path, Option<Self>> {
		if !stream.peek().is_some_and(|c| c.is_lowercase() || c == '_') {
			return Ok(None);
		}

		let start = stream.span();
		let name = stream
			.take_while(|c| c.is_lowercase() || c.is_ascii_digit() || c == '_')
			.expect("at least one element should exist, as we checked for lower || '_' earlier");

		let var = VariableName::new(name, opts).map_err(|err| err.error(start))?;

		Ok(Some(Self::Variable(var)))
	}

	pub fn parse<'path>(stream: &mut Stream<'src, 'path>, opts: &Options) -> Result<'path, Self> {
		let start =
			stream.peek().ok_or_else(|| ParseErrorKind::EmptySource.error(stream.span()))?;

		match *start {
			'0'..='9' => Ok(Self::parse_integer(stream, opts)?.unwrap()),
			'a'..'z' || start.is_lowercase() => todo!(),
			_ => todo!()
		}
	}

	// 	pub struct Stream<'src, 'path> {
	// 	chars: Chars<'src>,
	// 	source: ProgramSource<'path>,
	// 	lineno: Lineno,
	// }

	// impl<'src, 'path> Stream<'src, 'path> {
}
