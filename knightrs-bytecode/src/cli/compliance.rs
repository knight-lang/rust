use clap::ValueEnum;
use knightrs_bytecode::Options;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Compliance {
	/// Enables all compliance features
	All,

	/// Ensure containers are at most INTMAX elements long.
	CheckContainerLen,

	/// Constrain integers to 32 bits
	I32BitInts,

	/// Check for overflow in arithmetic operations
	CheckOverflow,

	/// Check function bounds for integer functions.
	// TODO: maybe have this, along with `check_overflow` be function-specific?
	CheckIntFnBounds,

	/// Ensure variables are at most 127 chars long
	ValidateVariableNameLen,

	/// Ensures that programs don't have more than 256 nested expressions.
	CheckExprNestingDepth,

	/// Ensures that programs don't CALL more than 1024 times.
	CheckForStackOverflow,

	/// Ensure at most 65535 variables are used
	ValidateVariableCount,

	/// Require programs to be exactly one token long.
	///
	/// Without this option, trailing tokens are ignored
	ForbidTrailingTokens,

	/// Only support BLOCKs in functions that the spec permits.
	///
	/// Without this, a handful of functions (such as `?` and `DUMP`) support them.
	StrictBlocks,

	/// Don't allow blocks to be converted to other types
	NoBlockConversions,

	/// Limit `RANDOM` to be only from 0 to 32767
	LimitRandomRange,

	/// Require `QUIT` to be called with ints from 0 to 127.
	CheckQuitStatusCode,

	/// Forbid some conversions (such as boolean -> list) that are allowed as an extension.
	StrictConversions,

	/// Ensure variables are actually assigned before use
	#[cfg(feature = "check-variables")]
	EnsureVariablesAssigned,

	/// Check for `( ... )` wrapping expressions
	#[cfg(feature = "check-parens")]
	CheckParens,
}

impl Compliance {
	/// Sets the relevant field(s) in `opts` to `enabled`.
	pub fn set(self, opts: &mut Options, enabled: bool) {
		match self {
			Self::All => {
				Self::CheckContainerLen.set(opts, enabled);
				Self::I32BitInts.set(opts, enabled);
				Self::CheckOverflow.set(opts, enabled);
				Self::CheckIntFnBounds.set(opts, enabled);
				Self::ValidateVariableNameLen.set(opts, enabled);
				Self::CheckExprNestingDepth.set(opts, enabled);
				Self::CheckForStackOverflow.set(opts, enabled);
				Self::ValidateVariableCount.set(opts, enabled);
				Self::ForbidTrailingTokens.set(opts, enabled);
				Self::StrictBlocks.set(opts, enabled);
				Self::NoBlockConversions.set(opts, enabled);
				Self::LimitRandomRange.set(opts, enabled);
				Self::CheckQuitStatusCode.set(opts, enabled);
				Self::StrictConversions.set(opts, enabled);

				#[cfg(feature = "check-parens")]
				Self::CheckParens.set(opts, enabled);

				#[cfg(feature = "check-variables")]
				Self::EnsureVariablesAssigned.set(opts, enabled);
			}

			Self::CheckContainerLen => opts.compliance.check_container_length = enabled,
			Self::I32BitInts => opts.compliance.i32_integer = enabled,
			Self::CheckOverflow => opts.compliance.check_overflow = enabled,
			Self::CheckIntFnBounds => opts.compliance.check_integer_function_bounds = enabled,
			Self::ValidateVariableNameLen => opts.compliance.variable_name_length = enabled,
			Self::CheckExprNestingDepth => opts.compliance.check_expression_nesting = enabled,
			Self::CheckForStackOverflow => opts.compliance.check_overflow = enabled,
			Self::ValidateVariableCount => opts.compliance.variable_count = enabled,
			Self::ForbidTrailingTokens => opts.compliance.forbid_trailing_tokens = enabled,
			Self::StrictBlocks => opts.compliance.strict_blocks = enabled,
			Self::NoBlockConversions => opts.compliance.no_block_conversions = enabled,
			Self::LimitRandomRange => opts.compliance.limit_rand_range = enabled,
			Self::CheckQuitStatusCode => opts.compliance.check_quit_status_codes = enabled,
			Self::StrictConversions => opts.compliance.strict_conversions = enabled,

			#[cfg(feature = "check-parens")]
			Self::CheckParens => opts.check_parens = enabled,

			#[cfg(feature = "check-variables")]
			Self::EnsureVariablesAssigned => opts.check_variables = enabled,
		}
	}
}
