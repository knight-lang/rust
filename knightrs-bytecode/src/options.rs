#![allow(clippy::struct_excessive_bools, reason = "the structs here are not state machines")]

/// The Knight version to support
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] // todo: ords?
#[cfg_attr(feature = "clap", derive(clap::ValueEnum))]
pub enum Version {
	#[cfg(feature = "older-knight-versions")]
	#[cfg_attr(feature = "clap", value(name = "2.0.1"))]
	V2_0_1,

	#[cfg(feature = "older-knight-versions")]
	#[cfg_attr(feature = "clap", value(name = "3.1.0"))]
	V3_1_0,

	#[cfg_attr(feature = "clap", value(name = "3.2.0"))]
	#[default]
	V3_2_0,
}

use crate::strings::Encoding;

#[derive(Debug, Default, Clone)]
pub struct Options {
	pub encoding: Encoding,

	pub version: Version,

	#[cfg(feature = "compliance")]
	pub compliance: Compliance,

	#[cfg(feature = "extensions")]
	pub extensions: Extensions,

	#[cfg(feature = "debugger")]
	pub debugger: Debugger,

	#[cfg(feature = "embedded")]
	pub embedded: Embedded,

	#[cfg(feature = "check-variables")]
	pub check_variables: bool,

	#[cfg(feature = "check-parens")]
	pub check_parens: bool, // TODO: also make this strict compliance

	#[cfg(feature = "stacktrace")]
	pub stacktrace: bool,
}

#[derive(Debug, Default, Clone)]
#[cfg(feature = "debugger")]
pub struct Debugger {
	pub print_each_line: bool,

	#[cfg(feature = "yydebug")]
	pub print_opcodes: bool,
}

#[derive(Debug, Default, Clone)]
#[cfg(feature = "embedded")]
pub struct Embedded {
	pub dont_exit_when_quitting: bool,
}

/// Options for additional compliance checking.
///
/// If `feature = "compliance"` is not specified, all of these are disabled.
#[derive(Debug, Default, Clone)]
#[cfg(feature = "compliance")]
pub struct Compliance {
	/// Ensure that [`KnString`] and [`List`]s have lengths no longer than [`i32::MAX`].
	///
	/// This usually doesn't happen during normal execution (as allocations that long are very rare),
	/// but can happen if `* str large_number` is used.
	///
	/// Note that this implementation always checks for lengths greater than [`isize::MAX`], as going
	/// beyond that can cause panics.
	pub check_container_length: bool, // make sure containers are within `i32::MAX`

	/// Ensures that that programs don't have more than [`crate::parser::MAX_EXPRESSION_NESTING`]
	/// nested expressions.
	///
	/// Without this, no nesting checking is performed.
	pub check_expression_nesting: bool,

	/// Ensures that that programs don't have a callstack of larger than
	/// [`crate::vm::MAX_CALLSTACK_DEPTH`].
	///
	/// Without this, no callstack length checking is performed.
	pub check_callstack_size: bool,

	/// Ensures that all [`Integer`] are strictly within [`i32`]'s bounds, as per the knight specs.
	///
	/// This ensure that _every_ operation that could create an [`Integer`] (including integer
	/// literals, string conversions, `LENGTH` of collections, etc) are checked.
	///
	/// Using this but not [`check_container_length`](Compliance::check_container_length) can cause
	/// getting the `LENGTH` of containers to fail.
	pub i32_integer: bool,

	/// Checks all [`Integer`] math operations for over/underflow.
	///
	/// Without this, all operations will wrap around.
	pub check_overflow: bool,

	/// Check to make sure all arguments to [`Integer`]'s arithmetic functions are within bounds.
	///
	/// This enables checks for negative bases in [`Integer::remainder`] and negative exponents in
	/// [`Integer::power`]. (Note that zero divisors for [`Integer::divide`] and zero bases for
	/// [`Integer::remainder`] are always checked, regardless of this option.)
	pub check_integer_function_bounds: bool,

	/// Ensures all variables are at most [`VariableName::MAX_NAME_LEN`] bytes long.
	///
	/// Without this, variables can be any length.
	pub variable_name_length: bool,

	/// Ensures that at most [`crate::vm::MAX_VARIABLE_COUNT`] variables are used.
	///
	/// Without this, there's no limit on the amount of variables that can be used.
	///
	/// Note that if this is enabled, it'll also check [`Extensions::BuiltinFns::assign_to_strings`]
	/// to make sure that not too many variables are created.
	pub variable_count: bool,

	/// Ensure programs are a single expression.
	///
	/// Without this, trailing tokens are allowed, and are simply ignored.
	pub forbid_trailing_tokens: bool,

	/// Verify that blocks are _exclusively_ used in functions that support them.
	///
	/// Without this, a handful of functions (such as [`Value::kn_equals`] and [`Value::kn_dump`])
	/// support blocks as an extension.
	pub strict_blocks: bool,

	/// Additionally, some `Block` conversions are defined, to speed up implementations.
	pub no_block_conversions: bool,

	/// Ensure that list comparison is striclty performed, i.e. ensure that invalid elements do not
	/// occur in either list before actually performing any comparisons.
	///
	/// Note that this doesn't interact with `strict_blocks`.
	pub strict_list_comparison: bool,

	/// Change [`Env::random`] to exclusively return integers within the range `0..=32767`.
	///
	/// Without this, [`Env::random`]'s maximum is bounded [`Integer::max`]. See also
	/// [`Extensions::breaking::random_can_be_negative`], which this option overrides.
	pub limit_rand_range: bool,

	/// Ensures that [`Env::quit`] is only ever called with statuses within `0..=127`.
	///
	/// Without this, any [`i32`] status is allowed. (But the OS determines how to handle larger
	/// statuses, and so may not return ones outside this range.)
	pub check_quit_status_codes: bool,

	/// Ensures that all conversions are strictly spec-conformant.
	///
	/// Without this, negative integer -> list conversions, and boolean -> list conversions are
	/// defined.
	pub strict_conversions: bool,

	/// Disables all `feature = "extensions"`, regardless of their setting.
	///
	/// Currently not implemented.
	pub disable_all_extensions: bool,

	/// Ensure function names are EXACTLY one of the predefined function names or a strict prefix
	/// thereof.
	pub exact_function_names: bool,
}

#[cfg(feature = "extensions")]
#[derive(Debug, Default, Clone)]
pub struct Extensions {
	pub builtin_fns: BuiltinFns,
	pub syntax: Syntax,
	pub types: Types,
	pub breaking: BreakingChanges,
	pub functions: Functions,
	pub negative_indexing: bool,
	pub argv: bool,
}

#[cfg(feature = "extensions")]
#[derive(Debug, Default, Clone)]
pub struct Types {
	pub floats: bool,   // not working, potential future idea.
	pub hashmaps: bool, // not working, potential future idea.
	pub classes: bool,  // not working, potential future idea.
}

#[cfg(feature = "extensions")]
#[derive(Debug, Default, Clone)]
pub struct Functions {
	/// Enables the `EVAL` function
	pub eval: bool,

	/// Enables the `VALUE` function
	pub value: bool,

	/// Enables the `` ` `` function
	pub system: bool,

	/// Enables the `USE` function
	pub r#use: bool,

	/// Enables the `` XSTACKTRACE `` function
	pub xstacktrace: bool,

	/// Enables the `` XSORT `` function
	pub xsort: bool,
}

#[cfg(feature = "extensions")]
#[derive(Debug, Default, Clone)]
pub struct BreakingChanges {
	pub negate_reverses_collections: bool, // not working, potential future idea.
	pub random_can_be_negative: bool,
}

#[cfg(feature = "extensions")]
#[derive(Debug, Default, Clone)]
pub struct Syntax {
	pub list_literals: bool,        // not working
	pub string_interpolation: bool, // not working
	pub control_flow: bool,         // XBREAK, XCONTINUE, XRETURN : partially working
}

#[cfg(feature = "extensions")]
#[derive(Debug, Default, Clone)]
pub struct BuiltinFns {
	pub boolean: bool,
	pub string: bool,
	pub list: bool,
	pub integer: bool,
	pub null: bool,

	pub assign_to_strings: bool,
	pub assign_to_random: bool,
}
