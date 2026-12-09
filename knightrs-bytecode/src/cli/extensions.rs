use clap::ValueEnum;
use knightrs_bytecode::Options;

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Extension {
	/// Enables all extensions
	All,

	/// Enable all extension types. UNIMPLEMENTED.
	Types,

	/// Enable floats. UNIMPLEMENTED.
	Float,

	/// Enable hashmaps. UNIMPLEMENTED.
	Hashmap,

	/// Enable classes. UNIMPLEMENTED.
	Classes,

	/// Enable negative indexing
	NegIndexing,

	/// Enable the extension functions. UNIMPLEMENTED.
	Fns,

	/// Enable the EVAL function.
	FnEval,

	/// Enable the VALUE function.
	FnValue,

	/// Enable the `` ` `` function.
	FnSystem,

	/// Enable the `XSTACKTRACE` function.
	FnXStacktrace,

	/// Enable the `XSORT` function.
	FnXSort,

	/// Add support for the `_argv` variable, which is additional arguments on the cli.
	Argv,

	/// Enable "breaking changes"
	BreakingChanges,

	/// UNIMPLEMENTED; enable `~COLL` to reverse it.
	BreakingChangesNegateRevCollection,

	/// UNIMPLEMENTED; enable `~COLL` to reverse it.
	BreakingChangesRandCanBeNegative,

	/// Enables all syntax-based extensions
	Syntax,

	/// Enable list literals
	ListLiteral,

	/// Enables string interpolation
	StringInterpolation,

	/// Enables control flow functions like XBREAK, XCONTINUE, XRETURN
	ControlFlow,

	/// Enables builtin fn extensions
	BuiltinFns,

	/// Enables boolean extension functions
	BuiltinFnsBoolean,

	/// Enables string extension functions
	BuiltinFnsString,

	/// Enables list extension functions
	BuiltinFnsList,

	/// Enables integer extension functions
	BuiltinFnsInteger,

	/// Enables null extension functions
	BuiltinFnsNull,

	/// Enables assigning to strings, which assigns to that variable
	BuiltinFnsAssignToStrings,

	/// Enables assigning to random, which seeds it
	BuiltinFnsAssignToRandom,
}

impl Extension {
	/// Prints all the extensions to stdout
	pub fn list() {
		// todo
		for variant in Self::value_variants() {
			if let Some(value) = variant.to_possible_value() {
				match value.get_help() {
					Some(help) => println!("{} — {help}", value.get_name()),
					None => println!("{}", value.get_name()),
				}
			}
		}
	}

	/// Sets the relevant field(s) in `opts` to `enabled`.
	pub fn set(self, opts: &mut Options, enabled: bool) {
		match self {
			Self::All => {
				Self::BuiltinFns.set(opts, enabled);
				Self::Syntax.set(opts, enabled);
				Self::Types.set(opts, enabled);
				Self::BreakingChanges.set(opts, enabled);
				Self::Fns.set(opts, enabled);
				Self::NegIndexing.set(opts, enabled);
				Self::Argv.set(opts, enabled);
			}

			Self::NegIndexing => opts.extensions.negative_indexing = enabled,
			Self::Argv => opts.extensions.argv = enabled,

			Self::Types => {
				Self::Float.set(opts, enabled);
				Self::Hashmap.set(opts, enabled);
				Self::Classes.set(opts, enabled);
			}
			Self::Float => opts.extensions.types.floats = enabled,
			Self::Hashmap => opts.extensions.types.hashmaps = enabled,
			Self::Classes => opts.extensions.types.classes = enabled,

			Self::Fns => {
				Self::FnEval.set(opts, enabled);
				Self::FnValue.set(opts, enabled);
				Self::FnSystem.set(opts, enabled);
				Self::FnXStacktrace.set(opts, enabled);
				Self::FnXSort.set(opts, enabled);
			}
			Self::FnEval => opts.extensions.functions.eval = enabled,
			Self::FnValue => opts.extensions.functions.value = enabled,
			Self::FnSystem => opts.extensions.functions.system = enabled,
			Self::FnXStacktrace => opts.extensions.functions.xstacktrace = enabled,
			Self::FnXSort => opts.extensions.functions.xsort = enabled,

			Self::BreakingChanges => {
				Self::BreakingChangesNegateRevCollection.set(opts, enabled);
				Self::BreakingChangesRandCanBeNegative.set(opts, enabled);
			}
			Self::BreakingChangesNegateRevCollection => {
				opts.extensions.breaking.negate_reverses_collections = enabled
			}
			Self::BreakingChangesRandCanBeNegative => {
				opts.extensions.breaking.random_can_be_negative = enabled
			}

			Self::Syntax => {
				Self::ListLiteral.set(opts, enabled);
				Self::StringInterpolation.set(opts, enabled);
				Self::ControlFlow.set(opts, enabled);
			}
			Self::ListLiteral => opts.extensions.syntax.list_literals = enabled,
			Self::StringInterpolation => opts.extensions.syntax.string_interpolation = enabled,
			Self::ControlFlow => opts.extensions.syntax.control_flow = enabled,

			Self::BuiltinFns => {
				Self::BuiltinFnsBoolean.set(opts, enabled);
				Self::BuiltinFnsString.set(opts, enabled);
				Self::BuiltinFnsList.set(opts, enabled);
				Self::BuiltinFnsInteger.set(opts, enabled);
				Self::BuiltinFnsNull.set(opts, enabled);
				Self::BuiltinFnsAssignToStrings.set(opts, enabled);
				Self::BuiltinFnsAssignToRandom.set(opts, enabled);
			}
			Self::BuiltinFnsBoolean => opts.extensions.builtin_fns.boolean = enabled,
			Self::BuiltinFnsString => opts.extensions.builtin_fns.string = enabled,
			Self::BuiltinFnsList => opts.extensions.builtin_fns.list = enabled,
			Self::BuiltinFnsInteger => opts.extensions.builtin_fns.integer = enabled,
			Self::BuiltinFnsNull => opts.extensions.builtin_fns.null = enabled,
			Self::BuiltinFnsAssignToStrings => opts.extensions.builtin_fns.assign_to_strings = enabled,
			Self::BuiltinFnsAssignToRandom => opts.extensions.builtin_fns.assign_to_random = enabled,
		}
	}
}
