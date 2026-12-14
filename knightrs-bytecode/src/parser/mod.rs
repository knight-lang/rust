mod error;
mod parser;
mod variable_name;

pub use error::*;
pub use parser::*;
pub use variable_name::VariableName;

pub trait Parseable<'src, 'path, 'gc> {
	type Output;

	fn parse(
		parser: &mut Parser<'_, 'src, 'path, 'gc>,
	) -> Result<Option<Self::Output>, ParseError<'path>>;
}

#[cfg(feature = "compliance")]
pub const MAX_EXPRESSION_NESTING: usize = 256;
