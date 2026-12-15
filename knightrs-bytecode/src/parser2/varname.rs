use super::{ParseErrorKind, Parseable};
use crate::container::RcOrRef;
use crate::options::Options;
use crate::parser::ParseError;
use crate::parser2::{Ast, Parser};
use crate::span::Span;
use crate::strings::KnStr;

use std::fmt::{self, Debug, Display, Formatter};

/// The name of a variable within Knight.
///
/// It's scoped to `'src`, but can be made static via [`VarName::become_owned`].
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct VarName<'src>(RcOrRef<'src, KnStr>);

impl Debug for VarName<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		write!(f, "VarName({:?})", self.0.as_str())
	}
}

impl Display for VarName<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		// TODO: remove `as_str` if we ever impl display
		Display::fmt(&self.0.as_str(), f)
	}
}

impl<'src> VarName<'src> {
	/// The maximum length that variables can have when compliance checking is disabled.
	pub const MAX_NAME_LEN: usize = 127;

	/// The name for the `argv` variable, used in extensions.
	#[cfg(feature = "extensions")]
	pub const VAR_ARGV: Self = {
		// COMPLIANCE: `argv` is a valid string in all contexts, and its length is always shorter
		// than `MAX_NAME_LEN`.
		Self::new_unvalidated(KnStr::new_unvalidated("argv"))
	};

	/// Creates a new [`VarName`] from the given `name`.
	///
	/// # Errors
	/// This returns an [`ParseErrorKind::VariableNameTooLong`] if compliance checking is compiled
	/// in, and `opts.compliance.variable_name_length` is enabled.
	pub fn new(name: &'src KnStr, opts: &Options) -> Result<Self, ParseErrorKind> {
		#[cfg(feature = "compliance")]
		if opts.compliance.variable_name_length && Self::MAX_NAME_LEN < name.len() {
			return Err(ParseErrorKind::VariableNameTooLong(name.to_owned().to_string()));
		}

		#[cfg(not(feature = "compliance"))]
		let _ = opts;

		// COMPLIANCE: We already checked earlier
		Ok(Self::new_unvalidated(name))
	}

	/// Constructs a new [`VarName`] without checking for compliance concerns.
	///
	/// # Compliance
	/// Callers should ensure that `name`'s length does not exceed [`VarName::MAX_NAME_LEN`], if
	/// the options that are being used checks for variable name length.
	#[must_use]
	pub const fn new_unvalidated(name: &'src KnStr) -> Self {
		Self(RcOrRef::new_ref(name))
	}

	/// Converts `self` into an owned version of a [`VarName`].
	#[must_use]
	pub fn become_owned(self) -> VarName<'static> {
		VarName(self.0.into_owned_a())
	}
}

// impl<'src, 'path, 'gc> Parseable<'src, 'path, 'gc> for VarName<'src> {
// 	fn parse(
// 		parser: &mut Parser<'src, 'path, 'gc, '_>,
// 	) -> Result<Option<Ast<'src, 'path, 'gc>>, ParseError<'path>> {
// 		if !parser.stream().peek().is_some_and(|c| c.is_lowercase() || c == '_') {
// 			return Ok(None);
// 		}

// 		let start = parser.stream.span();

// 		let name = parser
// 			.stream_mut()
// 			.take_while(|c| c.is_lowercase() || c.is_ascii_digit() || c == '_')
// 			.expect("at least one element should exist, as we checked for lower || '_' earlier");

// 		Self::new(name, parser.opts())
// 			.map_err(|err| parser.stream.error(err))
// 			.map(|x| Some(Ast { span: start, kind: super::ast::AstKind::Variable(x) }))
// 	}
// }
