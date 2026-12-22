use clap::ValueEnum;
use knightrs_bytecode::Options;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Feature {
	/// Ensure variables are actually assigned before use
	#[cfg(feature = "check-variables")]
	EnsureVariablesAssigned,

	/// Check for `( ... )` wrapping expressions
	#[cfg(feature = "check-parens")]
	CheckParens,

	/***********************************************************************************************
	 *                                          Debugger                                           *
	 ***********************************************************************************************/
	/// Enables all debugging features
	#[cfg(feature = "debugger")]
	Debugger,

	/// Print out each basic instruction as it's executed
	#[cfg(feature = "debugger")]
	PrintBasicInstructions,

	#[cfg(feature = "yydebug")]
	YYDebug,

	/// Print out each opcode
	#[cfg(feature = "yydebug")]
	PrintOpcodes,

	/***********************************************************************************************
	 *                                         Compliance                                          *
	 ***********************************************************************************************/
	/// Enables ALL compliance checks
	#[cfg(feature = "compliance")]
	Compliance,

	/// Ensure containers are at most INTMAX elements long.
	#[cfg(feature = "compliance")]
	CheckContainerLen,

	/// Constrain integers to 32 bits
	#[cfg(feature = "compliance")]
	I32BitInts,

	/// Check for overflow in arithmetic operations
	#[cfg(feature = "compliance")]
	CheckOverflow,

	/// Check function bounds for integer functions.
	// TODO: maybe have this, along with `check_overflow` be function-specific?
	#[cfg(feature = "compliance")]
	CheckIntFnBounds,

	/// Ensure variables are at most 127 chars long
	#[cfg(feature = "compliance")]
	ValidateVariableNameLen,

	/// Ensures that programs don't have more than 256 nested expressions.
	#[cfg(feature = "compliance")]
	CheckExprNestingDepth,

	/// Ensures that programs don't CALL more than 1024 times.
	#[cfg(feature = "compliance")]
	CheckForStackOverflow,

	/// Ensure at most 65535 variables are used
	#[cfg(feature = "compliance")]
	ValidateVariableCount,

	/// Require programs to be exactly one token long.
	///
	/// Without this option, trailing tokens are ignored
	#[cfg(feature = "compliance")]
	ForbidTrailingTokens,

	/// Only support BLOCKs in functions that the spec permits.
	///
	/// Without this, a handful of functions (such as `?` and `DUMP`) support them.
	#[cfg(feature = "compliance")]
	StrictBlocks,

	/// Don't allow blocks to be converted to other types
	#[cfg(feature = "compliance")]
	NoBlockConversions,

	/// Limit `RANDOM` to be only from 0 to 32767
	#[cfg(feature = "compliance")]
	LimitRandomRange,

	/// Require `QUIT` to be called with ints from 0 to 127.
	#[cfg(feature = "compliance")]
	CheckQuitStatusCode,

	/// Forbid some conversions (such as boolean -> list) that are allowed as an extension.
	#[cfg(feature = "compliance")]
	StrictConversions,

	/// Require EXACT function names or prefixes thereof (eg `R`, `RA`, `RAN`, ... `RANDOM`.)
	#[cfg(feature = "compliance")]
	ExactFunctionNames,

	/***********************************************************************************************
	 *                                         Extensions                                          *
	 ***********************************************************************************************/
	/// Enables ALL extension features
	#[cfg(feature = "extensions")]
	Extensions,

	/// Enable negative indexing
	#[cfg(feature = "extensions")]
	NegIndexing,

	/// Add support for the `_argv` variable, which is additional arguments on the cli.
	#[cfg(feature = "extensions")]
	Argv,

	/// Enable all extension types. UNIMPLEMENTED.
	#[cfg(feature = "extensions")]
	Types,

	/// Enable floats. UNIMPLEMENTED.
	#[cfg(feature = "extensions")]
	Float,

	/// Enable hashmaps. UNIMPLEMENTED.
	#[cfg(feature = "extensions")]
	Hashmap,

	/// Enable classes. UNIMPLEMENTED.
	#[cfg(feature = "extensions")]
	Classes,
	/// Enable the extension functions. UNIMPLEMENTED.
	#[cfg(feature = "extensions")]
	Fns,

	/// Enable the EVAL function.
	#[cfg(feature = "extensions")]
	FnEval,

	/// Enable the VALUE function.
	#[cfg(feature = "extensions")]
	FnValue,

	/// Enable the `` ` `` function.
	#[cfg(feature = "extensions")]
	FnSystem,

	/// Enable the USE function.
	#[cfg(feature = "extensions")]
	FnUse,

	/// Enable the `XSTACKTRACE` function.
	#[cfg(all(feature = "extensions", feature = "stacktrace"))]
	FnXStacktrace,

	/// Enable the `XSORT` function.
	#[cfg(feature = "extensions")]
	FnXSort,

	/// Enable "breaking changes"
	#[cfg(feature = "extensions")]
	BreakingChanges,

	/// UNIMPLEMENTED; enable `~COLL` to reverse it.
	#[cfg(feature = "extensions")]
	BreakingChangesNegateRevCollection,

	/// UNIMPLEMENTED; enable `~COLL` to reverse it.
	#[cfg(feature = "extensions")]
	BreakingChangesRandCanBeNegative,

	/// Enables all syntax-based extensions
	#[cfg(feature = "extensions")]
	Syntax,

	/// Enable list literals
	#[cfg(feature = "extensions")]
	ListLiteral,

	/// Enables string interpolation
	#[cfg(feature = "extensions")]
	StringInterpolation,

	/// Enables control flow functions like XBREAK, XCONTINUE, XRETURN
	#[cfg(feature = "extensions")]
	ControlFlow,

	/// Enables builtin fn extensions
	#[cfg(feature = "extensions")]
	BuiltinFns,

	/// Enables boolean extension functions
	#[cfg(feature = "extensions")]
	BuiltinFnsBoolean,

	/// Enables string extension functions
	#[cfg(feature = "extensions")]
	BuiltinFnsString,

	/// Enables list extension functions
	#[cfg(feature = "extensions")]
	BuiltinFnsList,

	/// Enables integer extension functions
	#[cfg(feature = "extensions")]
	BuiltinFnsInteger,

	/// Enables null extension functions
	#[cfg(feature = "extensions")]
	BuiltinFnsNull,

	/// Enables assigning to strings, which assigns to that variable
	#[cfg(feature = "extensions")]
	BuiltinFnsAssignToStrings,

	/// Enables assigning to random, which seeds it
	#[cfg(feature = "extensions")]
	BuiltinFnsAssignToRandom,
}

impl Feature {
	/// Sets the relevant field(s) in `opts` to `enabled`.
	pub fn set(self, opts: &mut Options, enabled: bool) {
		// If no features are compiled in, there's nothing to enable
		let _ = (&opts, enabled);

		match self {
			#[cfg(feature = "check-parens")]
			Self::CheckParens => opts.check_parens = enabled,

			#[cfg(feature = "check-variables")]
			Self::EnsureVariablesAssigned => opts.check_variables = enabled,

			/*****************************************************************************************
			 *                                       Debugger                                        *
			 *****************************************************************************************/
			#[cfg(feature = "debugger")]
			Self::Debugger => {
				Self::PrintBasicInstructions.set(opts, enabled);

				#[cfg(feature = "check-variables")]
				Self::EnsureVariablesAssigned.set(opts, enabled);

				#[cfg(feature = "check-parens")]
				Self::CheckParens.set(opts, enabled);
			}

			#[cfg(feature = "debugger")]
			Self::PrintBasicInstructions => opts.debugger.print_each_line = enabled,

			#[cfg(feature = "yydebug")]
			Self::YYDebug => {
				Self::PrintOpcodes.set(opts, enabled);
			}

			#[cfg(feature = "yydebug")]
			Self::PrintOpcodes => opts.debugger.print_opcodes = enabled,

			/*****************************************************************************************
			 *                                      Compliance                                       *
			 *****************************************************************************************/
			#[cfg(feature = "compliance")]
			Self::Compliance => {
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
				Self::ExactFunctionNames.set(opts, enabled);

				#[cfg(feature = "check-parens")]
				Self::CheckParens.set(opts, enabled);

				#[cfg(feature = "check-variables")]
				Self::EnsureVariablesAssigned.set(opts, enabled);
			}

			#[cfg(feature = "compliance")]
			Self::CheckContainerLen => opts.compliance.check_container_length = enabled,

			#[cfg(feature = "compliance")]
			Self::I32BitInts => opts.compliance.i32_integer = enabled,

			#[cfg(feature = "compliance")]
			Self::CheckOverflow => opts.compliance.check_overflow = enabled,

			#[cfg(feature = "compliance")]
			Self::CheckIntFnBounds => opts.compliance.check_integer_function_bounds = enabled,

			#[cfg(feature = "compliance")]
			Self::ValidateVariableNameLen => opts.compliance.variable_name_length = enabled,

			#[cfg(feature = "compliance")]
			Self::CheckExprNestingDepth => opts.compliance.check_expression_nesting = enabled,

			#[cfg(feature = "compliance")]
			Self::CheckForStackOverflow => opts.compliance.check_overflow = enabled,

			#[cfg(feature = "compliance")]
			Self::ValidateVariableCount => opts.compliance.variable_count = enabled,

			#[cfg(feature = "compliance")]
			Self::ForbidTrailingTokens => opts.compliance.forbid_trailing_tokens = enabled,

			#[cfg(feature = "compliance")]
			Self::StrictBlocks => opts.compliance.strict_blocks = enabled,

			#[cfg(feature = "compliance")]
			Self::NoBlockConversions => opts.compliance.no_block_conversions = enabled,

			#[cfg(feature = "compliance")]
			Self::LimitRandomRange => opts.compliance.limit_rand_range = enabled,

			#[cfg(feature = "compliance")]
			Self::CheckQuitStatusCode => opts.compliance.check_quit_status_codes = enabled,

			#[cfg(feature = "compliance")]
			Self::StrictConversions => opts.compliance.strict_conversions = enabled,

			#[cfg(feature = "compliance")]
			Self::ExactFunctionNames => opts.compliance.exact_function_names = enabled,

			/*****************************************************************************************
			 *                                      Extensions                                       *
			 *****************************************************************************************/
			#[cfg(feature = "extensions")]
			Self::Extensions => {
				Self::BuiltinFns.set(opts, enabled);
				Self::Syntax.set(opts, enabled);
				Self::Types.set(opts, enabled);
				Self::BreakingChanges.set(opts, enabled);
				Self::Fns.set(opts, enabled);
				Self::NegIndexing.set(opts, enabled);
				Self::Argv.set(opts, enabled);
			}

			#[cfg(feature = "extensions")]
			Self::NegIndexing => opts.extensions.negative_indexing = enabled,

			#[cfg(feature = "extensions")]
			Self::Argv => opts.extensions.argv = enabled,

			#[cfg(feature = "extensions")]
			Self::Types => {
				Self::Float.set(opts, enabled);
				Self::Hashmap.set(opts, enabled);
				Self::Classes.set(opts, enabled);
			}

			#[cfg(feature = "extensions")]
			Self::Float => opts.extensions.types.floats = enabled,

			#[cfg(feature = "extensions")]
			Self::Hashmap => opts.extensions.types.hashmaps = enabled,

			#[cfg(feature = "extensions")]
			Self::Classes => opts.extensions.types.classes = enabled,

			#[cfg(feature = "extensions")]
			Self::Fns => {
				Self::FnEval.set(opts, enabled);
				Self::FnValue.set(opts, enabled);
				Self::FnSystem.set(opts, enabled);
				Self::FnUse.set(opts, enabled);
				#[cfg(feature = "stacktrace")]
				Self::FnXStacktrace.set(opts, enabled);
				Self::FnXSort.set(opts, enabled);
			}

			#[cfg(feature = "extensions")]
			Self::FnEval => opts.extensions.functions.eval = enabled,

			#[cfg(feature = "extensions")]
			Self::FnValue => opts.extensions.functions.value = enabled,

			#[cfg(feature = "extensions")]
			Self::FnSystem => opts.extensions.functions.system = enabled,

			#[cfg(feature = "extensions")]
			Self::FnUse => opts.extensions.functions.r#use = enabled,

			#[cfg(all(feature = "extensions", feature = "stacktrace"))]
			Self::FnXStacktrace => opts.extensions.functions.xstacktrace = enabled,

			#[cfg(feature = "extensions")]
			Self::FnXSort => opts.extensions.functions.xsort = enabled,

			#[cfg(feature = "extensions")]
			Self::BreakingChanges => {
				Self::BreakingChangesNegateRevCollection.set(opts, enabled);
				Self::BreakingChangesRandCanBeNegative.set(opts, enabled);
			}

			#[cfg(feature = "extensions")]
			Self::BreakingChangesNegateRevCollection => {
				opts.extensions.breaking.negate_reverses_collections = enabled
			}

			#[cfg(feature = "extensions")]
			Self::BreakingChangesRandCanBeNegative => {
				opts.extensions.breaking.random_can_be_negative = enabled
			}

			#[cfg(feature = "extensions")]
			Self::Syntax => {
				Self::ListLiteral.set(opts, enabled);
				Self::StringInterpolation.set(opts, enabled);
				Self::ControlFlow.set(opts, enabled);
			}

			#[cfg(feature = "extensions")]
			Self::ListLiteral => opts.extensions.syntax.list_literals = enabled,

			#[cfg(feature = "extensions")]
			Self::StringInterpolation => opts.extensions.syntax.string_interpolation = enabled,

			#[cfg(feature = "extensions")]
			Self::ControlFlow => opts.extensions.syntax.control_flow = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFns => {
				Self::BuiltinFnsBoolean.set(opts, enabled);
				Self::BuiltinFnsString.set(opts, enabled);
				Self::BuiltinFnsList.set(opts, enabled);
				Self::BuiltinFnsInteger.set(opts, enabled);
				Self::BuiltinFnsNull.set(opts, enabled);
				Self::BuiltinFnsAssignToStrings.set(opts, enabled);
				Self::BuiltinFnsAssignToRandom.set(opts, enabled);
			}

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsBoolean => opts.extensions.builtin_fns.boolean = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsString => opts.extensions.builtin_fns.string = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsList => opts.extensions.builtin_fns.list = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsInteger => opts.extensions.builtin_fns.integer = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsNull => opts.extensions.builtin_fns.null = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsAssignToStrings => opts.extensions.builtin_fns.assign_to_strings = enabled,

			#[cfg(feature = "extensions")]
			Self::BuiltinFnsAssignToRandom => opts.extensions.builtin_fns.assign_to_random = enabled,
		}
	}
}
