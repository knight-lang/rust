mod function;

#[cfg(feature = "check-parens")]
mod parens;

use super::VariableName;
use crate::parser::{ParseError, ParseErrorKind, Parseable};
use crate::program::{Compiler, DeferredJump, JumpIndex, Program};
use crate::span::{ProgramSource, Span};
use crate::Gc;
use crate::{Environment, Options};

pub struct Parser<'env, 'src, 'path, 'gc> {
	env: &'env mut Environment<'gc>,
	filename: ProgramSource<'path>,
	source: &'src str, // can't use `KnStr` b/c it has a length limit.
	compiler: Compiler<'src, 'path, 'gc>,
	lineno: usize,
	#[cfg(feature = "compliance")]
	expr_depth: usize,

	// Start is loop begin, vec is those to jump to loop end
	loops: Vec<(JumpIndex, Vec<DeferredJump>)>,
}

#[cfg(feature = "compliance")]
fn validate_source<'path>(
	source: &str,
	filename: ProgramSource<'path>,
	opts: &Options,
) -> Result<(), ParseError<'path>> {
	let Err(err) = opts.encoding.validate(source) else {
		return Ok(());
	};

	// figure out the line number; we can do btyes cause the encoding only fails in ascii and knight
	// 1 + because line numbering starts at 1
	let lineno = 1 + source.as_bytes().iter().take(err.position).filter(|&&c| c == b'\n').count();

	let whence = Span::new(filename, lineno.try_into().unwrap());
	Err(ParseErrorKind::InvalidCharInEncoding(opts.encoding, err.character).error(whence))
}

impl<'env, 'src, 'path, 'gc> Parser<'env, 'src, 'path, 'gc> {
	pub fn new(
		env: &'env mut Environment<'gc>,
		filename: ProgramSource<'path>,
		source: &'src str,
	) -> Result<Self, ParseError<'path>> {
		#[cfg(feature = "compliance")]
		validate_source(source, filename, env.opts())?;

		Ok(Self {
			compiler: Compiler::new(Span::new(filename, 1.try_into().unwrap()), env.gc()),
			env,
			filename,
			source,
			lineno: 1,
			loops: Vec::new(),
			#[cfg(feature = "compliance")]
			expr_depth: 0,
		})
	}

	#[must_use]
	pub fn compiler(&mut self) -> &mut Compiler<'src, 'path, 'gc> {
		&mut self.compiler
	}

	#[must_use]
	pub fn compiler_opts(&mut self) -> (&mut Compiler<'src, 'path, 'gc>, &Options) {
		(&mut self.compiler, self.env.opts())
	}

	#[must_use]
	pub fn opts(&self) -> &Options {
		self.env.opts()
	}

	#[must_use]
	pub fn gc(&self) -> &'gc Gc {
		self.env.gc()
	}

	#[must_use]
	pub fn peek(&self) -> Option<char> {
		self.source.chars().next()
	}

	/// Gets, and advances past, the next character if `cond` matches.
	pub fn advance_if<F>(&mut self, cond: F) -> Option<char>
	where
		F: AdvanceIfCondition,
	{
		let mut chars = self.source.chars();

		let head = chars.next()?;
		if !cond.should_advance(head) {
			return None;
		}

		if head == '\n' {
			self.lineno += 1;
			#[cfg(feature = "stacktrace")]
			self.compiler.record_source_location(self.location());
		}

		self.source = chars.as_str();
		Some(head)
	}

	/// Advance unequivocally.
	pub fn advance(&mut self) -> Option<char> {
		self.advance_if(|_| true)
	}

	/// Takes characters from while `func` returns true. `None` is returned if nothing was parsed.
	pub fn take_while<F>(&mut self, mut func: F) -> Option<&'src str>
	where
		F: FnMut(char) -> bool,
	{
		let start = self.source;

		while self.peek().is_some_and(&mut func) {
			self.advance();
		}

		if start.len() == self.source.len() {
			return None;
		}

		Some(start.get(..start.len() - self.source.len()).unwrap())
	}

	/// Removes leading whitespace and comments, returning whether anything _was_ stripped.
	pub fn strip_whitespace_and_comments(&mut self) -> Option<&'src str> {
		let start = self.source;

		let check_parens = {
			#[cfg(feature = "check-parens")]
			{
				self.opts().check_parens
			}
			#[cfg(not(feature = "check-parens"))]
			{
				false
			}
		};

		let check_expression_nesting = {
			#[cfg(feature = "compliance")]
			{
				self.env.opts().compliance.check_expression_nesting
			}
			#[cfg(not(feature = "compliance"))]
			{
				false
			}
		};

		// TODO: when not in stacktrace mode, consider (, ), and : as whitespace
		loop {
			// strip all leading whitespace, if any.
			self.take_while(|c| {
				if c.is_whitespace() {
					return true;
				}

				match c {
					'(' | ')' => !check_parens,
					':' => !check_expression_nesting,
					_ => false,
				}
			});

			// If we're not at the start of a comment, break out
			if self.advance_if('#').is_none() {
				break;
			}

			// Eat a comment.
			self.take_while(|chr| chr != '\n');
		}

		if start.len() == self.source.len() {
			return None;
		}

		Some(start.get(..start.len() - self.source.len()).unwrap())
	}

	#[must_use]
	pub fn location(&self) -> Span<'path> {
		Span::new(self.filename, self.lineno.try_into().unwrap())
	}

	/// Removes the remainder of a keyword function.
	pub fn strip_keyword_function(&mut self) -> Option<&'src str> {
		self.take_while(|c| c.is_uppercase() || c == '_')
	}

	/// Creates an error at the current source code position.
	#[must_use]
	pub fn error(&self, kind: ParseErrorKind) -> ParseError<'path> {
		kind.error(self.location())
	}

	/// Parses a whole program, returning a [`Value`] corresponding to its ast.
	///
	/// This will return an [`ErrorKind::TrailingTokens`] if [`forbid_trailing_tokens`](
	/// crate::env::flags::Compliance::forbid_trailing_tokens) is set.
	pub fn parse_program(mut self) -> Result<Program<'src, 'path, 'gc>, ParseError<'path>> {
		self.parse_expression()?;

		// If we forbid any trailing tokens, then see if we could have parsed anything else.
		#[cfg(feature = "compliance")]
		if self.env.opts().compliance.forbid_trailing_tokens
			&& !matches!(self.parse_expression().map_err(|e| e.kind), Err(ParseErrorKind::EmptySource))
		{
			return Err(self.error(ParseErrorKind::TrailingTokens));
		}

		// SAFETY: this program ensures that things are built properly
		Ok(unsafe { self.compiler.build() })
	}

	/// Parses a single expression and returns it.
	pub fn parse_expression(&mut self) -> Result<(), ParseError<'path>> {
		#[cfg(feature = "compliance")]
		{
			if self.env.opts().compliance.check_expression_nesting
				&& self.expr_depth >= crate::parser::MAX_EXPRESSION_NESTING
			{
				return Err(self.error(ParseErrorKind::TooManyNestedExpressions));
			}

			self.expr_depth += 1;
		}

		let result = self.parse_expression_without_depth();

		#[cfg(feature = "compliance")]
		{
			self.expr_depth -= 1;
		}

		result
	}

	fn parse_expression_without_depth(&mut self) -> Result<(), ParseError<'path>> {
		self.strip_whitespace_and_comments();

		if let Some(integer) = crate::value::Integer::parse(self)? {
			self.compiler.push_constant(integer.into());
			return Ok(());
		}

		if let Some(boolean) = crate::value::Boolean::parse(self)? {
			self.compiler.push_constant(boolean.into());
			return Ok(());
		}

		if let Some(null) = crate::value::Null::parse(self)? {
			self.compiler.push_constant(null.into());
			return Ok(());
		}

		if let Some(list) = crate::value::List::parse(self)? {
			unsafe {
				list.with_inner(|inner| self.compiler.push_constant(inner.into()));
			}
			return Ok(());
		}
		if let Some(string) = crate::value::KnString::parse(self)? {
			unsafe {
				string.with_inner(|inner| self.compiler.push_constant(inner.into()));
			}
			return Ok(());
		}

		if let Some((varname, span)) = VariableName::parse(self)? {
			self.compiler.get_variable(varname, self.env.opts()).map_err(|err| err.error(span))?;
			return Ok(());
		}

		#[cfg(feature = "check-parens")]
		if self.env.opts().check_parens && parens::parse_parens(self)? {
			return Ok(());
		}

		if function::Function::parse(self)? {
			return Ok(());
		}

		let chr = self.peek().ok_or_else(|| self.error(ParseErrorKind::EmptySource))?;
		Err(self.error(ParseErrorKind::UnknownTokenStart(chr)))
	}
}

/// Helper trait for [`Praser::advance_if`].
pub trait AdvanceIfCondition {
	/// Checks to see whether we should advance past `chr`.
	fn should_advance(self, chr: char) -> bool;
}

impl<T: FnOnce(char) -> bool> AdvanceIfCondition for T {
	fn should_advance(self, chr: char) -> bool {
		self(chr)
	}
}

impl AdvanceIfCondition for char {
	fn should_advance(self, chr: char) -> bool {
		self == chr
	}
}
