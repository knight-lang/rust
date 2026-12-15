#![cfg_attr(debug_assertions, allow(unused))]

pub mod ast;
pub mod stream;
mod varname;
use crate::gc::{AsValueInner, GcRoot};
use crate::iseq::context::Context;
pub use crate::parser::{ParseError, ParseErrorKind};
pub use ast::Ast;
pub use stream::Stream;
pub use varname::VarName;

use crate::strings::KnStr;
use crate::Value;
use crate::{Environment, Gc, Options};
use std::cell::RefCell;

/// The result from attempting to parse something
pub type Result<'path, T> = std::result::Result<T, ParseError<'path>>;

/// Trait for types that wished to parsed by a [`Parser`].
///
/// Note that the `parse` function does not have to return something strictly related to the
/// implementing type
pub trait Parseable<'src, 'path, 'gc> {
	/// Attempt to parse a new [`Ast`] from the `parser`. Returns `None` if there was nothing to parse.
	fn parse<'opts>(
		parser: &mut Parser<'src, 'path, 'gc, 'opts>,
	) -> Result<'path, Option<Ast<'src, 'path, 'gc>>>;
}

#[cfg(feature = "custom-types")]
type ParseFn<'src, 'path, 'gc, 'opts> =
	dyn Fn(&mut Parser<'src, 'path, 'gc, 'opts>) -> Result<'path, Option<Ast<'src, 'path, 'gc>>>;

/// Type responsible for parsing the source code and creating [`Ast`]s, which can be compiled.
pub struct Parser<'src, 'path, 'gc, 'opts> {
	stream: Stream<'src, 'path>,
	gc: &'gc Gc,
	context: Context<'src, 'gc, 'opts>,

	#[cfg(feature = "custom-types")]
	custom_parsers: RefCell<Vec<Box<ParseFn<'src, 'path, 'gc, 'opts>>>>,
}

impl<'src, 'path, 'gc, 'opts> Parser<'src, 'path, 'gc, 'opts> {
	/// Creates a new [`Parser`].
	#[must_use]
	pub fn new(
		stream: Stream<'src, 'path>,
		gc: &'gc Gc,
		context: &Context<'src, 'gc, 'opts>,
	) -> Self {
		Self {
			stream,
			gc,
			context,

			#[cfg(feature = "custom-types")]
			custom_parsers: Vec::new().into(),
		}
	}

	/// Adds a new parsing function to the parser.
	///
	/// This must be called before any parsing is initiated, otherwise it'll panic.
	#[cfg(feature = "custom-types")]
	pub fn add_custom_parserfn<T: Parseable<'src, 'path, 'gc> + 'static>(&mut self) {
		self.custom_parsers.borrow_mut().push(Box::new(T::parse))
	}

	/// Gets an immutable reference to the stream.
	#[must_use]
	pub fn stream(&self) -> &Stream<'src, 'path> {
		&self.stream
	}

	/// Gets a mutable reference to the stream.
	#[must_use]
	pub fn stream_mut(&mut self) -> &mut Stream<'src, 'path> {
		&mut self.stream
	}

	/// Gets the options for the program.
	#[must_use]
	pub fn opts(&self) -> &'opts Options {
		&self.opts
	}

	/// Gets the garbage collector for the program.
	#[must_use]
	pub fn gc(&self) -> &'gc Gc {
		&self.gc
	}
}

/// Parsing functions
impl<'src, 'path, 'gc, 'opts> Parser<'src, 'path, 'gc, 'opts> {
	/// Removes leading whitespace and comments, returning whatever was stripped.
	pub fn strip_whitespace_and_comments(&mut self) -> Option<&'src KnStr> {
		let start = self.stream.remainder();

		let check_parens = cfg_select! {
			feature = "check-parens" => self.opts().check_parens,
			_ => false
		};

		let check_expression_nesting = cfg_select! {
			feature = "compliance" => self.opts().compliance.check_expression_nesting,
			_ => false
		};

		loop {
			// strip all leading whitespace, if any.
			self.stream.take_while(|c| {
				if c.is_whitespace() {
					return true;
				}

				match *c {
					'(' | ')' => !check_parens,
					':' => !check_expression_nesting,
					_ => false,
				}
			});

			// If we're not at the start of a comment, break out
			if self.stream.advance_if('#').is_none() {
				break;
			}

			// Eat a comment.
			self.stream.take_while(|chr| chr != '\n');
		}

		let remainder_len = self.stream.remainder().len();
		if start.len() == self.stream.remainder().len() {
			return None;
		}

		Some(start.get(..start.len() - remainder_len).unwrap())
	}

	pub fn parse(&mut self) -> Result<'path, Ast<'src, 'path, 'gc>> {
		self.strip_whitespace_and_comments();

		#[cfg(feature = "custom-types")]
		{
			if self.custom_parsers.borrow().len() != 0 {
				todo!()
			}
			// let i = 0;
			// while i < self.custom_parsers.borrow().len() {
			// 	if let Some(ast) = self.custom_parsers.borrow()[i](self)? {
			// 		return Ok(ast);
			// 	}
			// }
		}

		if let Some(ast) = VarName::parse(self)? {
			return Ok(ast);
		}
		// if let Some(int) = crate::value::Integer::parse(self)? {
		// 	return Ok(Ast { span, kind: ast::AstKind::Literal(int.into()) });
		// }

		todo!()
	}

	// pub fn parse_string(&mut self) -> Result<'path, Option<Ast<'src, 'path, 'gc>>> {
	// 	#[cfg(feature = "extensions")]
	// 	if self.opts.extensions.syntax.string_interpolation && self.stream.starts_with("X\"")
	// 		|| self.stream.starts_with("X\'")
	// 	{
	// 		todo!("string string_interpolation");
	// 	}

	// 	let Some(quote) = self.stream.advance_if(|c| c == '\'' || c == '\"') else {
	// 		return Ok(None);
	// 	};

	// 	let span = self.stream.span();

	// 	// empty stings are allowed to exist
	// 	let contents = self.stream.take_while(|c| c != quote).unwrap_or_default();

	// 	if self.stream.advance_if(quote).is_none() {
	// 		return Err(ParseErrorKind::MissingEndingQuote(*quote).error(span));
	// 	}

	// 	let string = crate::value::KnString::new(contents.to_string(), self.opts(), self.gc())
	// 		.map_err(|err| ParseErrorKind::from(err).error(span))?;

	// 	self.Ok(Some(string))
	// }
}
