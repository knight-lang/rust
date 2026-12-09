#![allow(unused)] // tmeporarily
#![allow(clippy::doc_markdown, reason = "doc comments are actually --help usages")]
use std::path::PathBuf;

#[cfg(feature = "extensions")]
mod extensions;

#[cfg(feature = "compliance")]
mod compliance;

use std::str::FromStr;

use clap::{error, ArgAction, CommandFactory, FromArgMatches, Parser, ValueEnum};
use knightrs_bytecode::{parser::source_location::ProgramSource, Options};

const VERSION_STRING: &'static str = concat!(
	env!("CARGO_PKG_VERSION"),
	" ",
	cfg_select! { debug_assertions => "(debug)", _ => "(release)" },
	":",
	cfg_select! { feature = "extensions" => " extensions", _ => "" },
	cfg_select! { feature = "compliance" => " compliance", _ => "" },
	cfg_select! { feature = "debugger"   => " debugger", _ => "" },
	cfg_select! { feature = "older_knight_versions" => " older_knight_versions", _ => "" },
);

#[derive(Debug, Clone, Copy)]
struct PossiblyNegated<T> {
	enabled: bool,
	value: T,
}

#[derive(Parser, Debug)]
#[command(version, about, long_about = None, long_version = VERSION_STRING)]
struct Cli {
	/// The expression to execute; multiple may be provided, and are run in-order.
	///
	/// Mutually exclusive with `file`.
	#[arg(short, long, overrides_with = "file")]
	expression: Vec<String>,

	/// The list of files to read programs from. Mutually exclusive with `-e`.
	#[arg(short, long)]
	file: Vec<PathBuf>,

	/// Additional arguments
	#[arg(trailing_var_arg = true)]
	argv: Vec<String>,
	// .next_help_heading(heading)

	/***************************************************************************
	 *                                  Misc                                   *
	 ***************************************************************************/
	/// The version of Knight to emulate
	#[arg(long, value_enum, default_value_t)]
	#[cfg(feature = "older_knight_versions")]
	knight_version: knightrs_bytecode::options::Version,

	/// The encoding to use
	// It defaults to UTF8 normally, but when compliance is enabled it defaults
	// to Knight. Only enabled when either extensions or compliance are set,
	// as otherwise it just defaults to uf8.
	#[arg(long, value_enum, default_value_t)]
	encoding: knightrs_bytecode::strings::Encoding,

	/***************************************************************************
	 *                                Debugger                                 *
	 ***************************************************************************/
	/// Enable all debugger features
	#[arg(short, long, overrides_with = "_no_debugger")]
	debugger: bool,
	/// Undoes debugger
	#[arg(long, hide_short_help = true)]
	_no_debugger: bool, // underscore because nothing checks for it

	/// Print out stacktraces
	#[arg(long, hide_short_help = true, overrides_with = "no_stacktrace")]
	stacktrace: bool,
	/// Undoes stacktrace
	#[arg(long, hide_short_help = true)]
	no_stacktrace: bool,

	/// Ensure variables are always assigned
	#[arg(long, hide_short_help = true, overrides_with = "no_check_variables")]
	check_variables: bool,
	/// Undoes check_variables
	#[arg(long, hide_short_help = true)]
	no_check_variables: bool,

	/// Ensure parens are always balanced
	#[arg(long, hide_short_help = true, overrides_with = "no_check_parens")]
	check_parens: bool,
	/// Undoes check_parens
	#[arg(long, hide_short_help = true)]
	no_check_parens: bool,

	/// Print out each line's location as it's executed.
	#[arg(long, hide_short_help = true, overrides_with = "no_print_each_line")]
	print_each_line: bool,
	/// Undoes print_each_line
	#[arg(long, hide_short_help = true)]
	no_print_each_line: bool,

	/// Print out each line's location as it's executed.
	#[arg(long, hide_short_help = true, overrides_with = "no_print_opcodes")]
	print_opcodes: bool,
	/// Undoes no_print_opcodes
	#[arg(long, hide_short_help = true)]
	no_print_opcodes: bool,

	/***************************************************************************
	 *                               Compliance                                *
	 ***************************************************************************/
	/// Enable the specified compliance feature(s)
	#[cfg(feature = "compliance")]
	#[arg(long, action = ArgAction::Append, value_delimiter = ',')]
	compliance: Vec<PossiblyNegated<compliance::Compliance>>,

	/// Enables all compliance features
	#[cfg(feature = "compliance")]
	#[arg(short = 'c', long)]
	all_compliance: bool,

	/// Like --all-compliance, except non-compliant flags are ignored
	#[cfg(feature = "compliance")]
	#[arg(short = 'C', long)]
	strict_compliance: bool,

	/***************************************************************************
	 *                               Extensions                                *
	 ***************************************************************************/
	/// Enables all extensions
	#[cfg(feature = "extensions")]
	#[arg(short = 'E', long, action = ArgAction::SetTrue)]
	all_extensions: bool,

	/// Enables the specified extensions
	#[cfg(feature = "extensions")]
	#[arg(long, action = ArgAction::Append, value_delimiter = ',')]
	extension: Vec<PossiblyNegated<extensions::Extension>>,

	/// List all extensions
	#[cfg(feature = "extensions")]
	#[arg(long)]
	list_extensions: bool,

	/***************************************************************************
	 *                                Embedded                                 *
	 ***************************************************************************/
	/// Enable all "embedded" features
	#[arg(long)]
	embedded: bool,

	/// Should exit when quitting the app
	#[arg(long, hide_short_help = true)]
	exit_when_quit: bool,
}

impl<T: ValueEnum> FromStr for PossiblyNegated<T> {
	type Err = String;

	fn from_str(input: &str) -> Result<Self, Self::Err> {
		let (input, enabled) = if let Some(stripped) = input.strip_prefix("no-") {
			(stripped, false)
		} else {
			(input, true)
		};

		T::from_str(input, true).map(|value| Self { enabled, value })
	}
}

/*
impl Cli {
	pub fn options(&self) -> clap::error::Result<Options> {
		#[allow(unused_mut)] // only needed for when no other extensions are enabled
		let mut opts = Options::default();

		macro_rules! check_option {
			(
				feature = $feature:literal, default = $default:expr;
				$(opts.$($target:ident).+ = $yes:ident, $no:ident;)*
			) => {
				#[allow(unused)]
				let default = $default;

				#[cfg(not(feature = $feature))]
				if default $(|| self.$yes)* {
					return Err(clap::Error::raw(
						clap::error::ErrorKind::ArgumentConflict,
						concat!("feature ", $feature, " is not enabled!")
					));
				}

				#[cfg(feature = $feature)]
				{
					$(
						opts.$($target).+ = if self.$yes {
							true
						} else if self.$no {
							false
						} else {
							default
						};
					)*
				}
			};
		}

		#[cfg(feature = "older_knight_versions")]
		{
			opts.version = self.knight_version;
		}

		opts.encoding = self.encoding;

		#[cfg(feature = "compliance")]
		if self.strict_compliance {
			opts.encoding = knightrs_bytecode::strings::Encoding::Knight;
		}

		check_option! {
			feature = "debugger", default = self.debugger;

			opts.debugger.stacktrace = stacktrace, no_stacktrace;
			opts.debugger.print_each_line = print_each_line, no_print_each_line;
		}
		check_option! {
			feature = "debugger", default = false;
			opts.debugger.print_opcodes = print_opcodes, no_print_opcodes;
		}

		#[cfg(feature = "check-parens")]
		check_option! {
			feature = "check-parens", default = true;
			opts.check_parens = check_parens, no_check_parens;
		}
		#[cfg(feature = "check-variables")]
		check_option! {
			feature = "check-variables", default = true;
			opts.check_variables = check_variables, no_check_variables;
		}

		check_option! {
			feature = "embedded", default = self.embedded;
			// opts.embedded.dont_exit_when_quitting = dont_exit_when_quitting, no_dont_exit_when_quitting;
		}

		check_option! {
			feature = "compliance", default = self.compliance || self.strict_compliance;

			opts.compliance.i32_integer = i32_bit_ints, no_i32_bit_ints;
			opts.compliance.check_overflow = check_overflow, no_check_overflow;
			opts.compliance.check_integer_function_bounds = check_int_fn_bounds, no_check_int_fn_bounds;
			opts.compliance.variable_name_length = validate_variable_name_len, no_validate_variable_name_len;
			opts.compliance.check_expression_nesting = check_expr_nesting_depth, no_check_expr_nesting_depth;
			opts.compliance.check_callstack_size = check_for_stackoverflow, no_check_for_stackoverflow;
			opts.compliance.variable_count = validate_variable_count, no_validate_variable_count;
			opts.compliance.forbid_trailing_tokens = forbid_trailing_tokens, no_forbid_trailing_tokens;
			opts.compliance.strict_blocks = strict_blocks, no_strict_blocks;
			opts.compliance.no_block_conversions = no_block_conversions, no_no_block_conversions;
			opts.compliance.limit_rand_range = limit_random_range, no_limit_random_range;
			opts.compliance.check_quit_status_codes = check_quit_status_code, no_check_quit_status_code;
			opts.compliance.strict_conversions = strict_conversions, no_strict_conversions;
		}

		if !self.strict_compliance {
			check_option! {
				feature = "extensions", default = self.extensions;


				// opts.extensions.types.types = ext_types, no_ext_types;
				opts.extensions.types.floats = ext_float, no_ext_float;
				opts.extensions.types.hashmaps = ext_hashmap, no_ext_hashmap;
				opts.extensions.types.classes = ext_classes, no_ext_classes;
				opts.extensions.negative_indexing = ext_neg_indexing, no_ext_neg_indexing;

				// opts.extensions.functions = ext_fns, no_ext_fns;
				opts.extensions.functions.eval = ext_fn_eval, no_ext_fn_eval;
				opts.extensions.functions.value = ext_fn_value, no_ext_fn_value;
				opts.extensions.functions.system = ext_fn_system, no_ext_fn_system;
				opts.extensions.functions.xstacktrace = ext_fn_xstacktrace, no_ext_fn_xstacktrace;
				opts.extensions.functions.xsort = ext_fn_xsort, no_ext_fn_xsort;
				opts.extensions.argv = ext_argv, no_ext_argv;

				// opts.extensions.breaking = ext_breaking_changes, no_ext_breaking_changes;
				opts.extensions.breaking.negate_reverses_collections = ext_breaking_changes_negate_rev_collection, no_ext_breaking_changes_negate_rev_collection;
				opts.extensions.breaking.random_can_be_negative = ext_breaking_changes_rand_can_be_negative, no_ext_breaking_changes_rand_can_be_negative;

				// syntax
				opts.extensions.syntax.list_literals = ext_list_literal, no_ext_list_literal;
				opts.extensions.syntax.string_interpolation = ext_string_interpolation, no_ext_string_interpolation;
				opts.extensions.syntax.control_flow = ext_control_flow, no_ext_control_flow;

				// builtin fns
				opts.extensions.builtin_fns.boolean = ext_builtin_fns_boolean, no_ext_builtin_fns_boolean;
				opts.extensions.builtin_fns.string = ext_builtin_fns_string, no_ext_builtin_fns_string;
				opts.extensions.builtin_fns.list = ext_builtin_fns_list, no_ext_builtin_fns_list;
				opts.extensions.builtin_fns.integer = ext_builtin_fns_integer, no_ext_builtin_fns_integer;
				opts.extensions.builtin_fns.null = ext_builtin_fns_null, no_ext_builtin_fns_null;
				opts.extensions.builtin_fns.assign_to_strings = ext_builtin_fns_assign_to_strings, no_ext_builtin_fns_assign_to_strings;
				opts.extensions.builtin_fns.assign_to_random = ext_builtin_fns_assign_to_random, no_ext_builtin_fns_assign_to_random;
			}
		}

		Ok(opts)
	}
}*/

pub struct CliOpts {
	options: Options,
	cli: Cli,
}

impl CliOpts {
	pub fn from_argv() -> Self {
		let mut command = Cli::command();
		let matches = command.get_matches_mut();

		let cli = Cli::from_arg_matches(&matches).expect("todo good error");

		let mut options = Options::default();

		// Build events in command-line order.
		#[cfg(feature = "extensions")]
		{
			if matches.get_one::<bool>("list_extensions").copied().unwrap_or(false) {
				extensions::Extension::list();
				std::process::exit(0);
			}

			if matches.get_one::<bool>("all_extensions").copied().unwrap_or(false) {
				extensions::Extension::All.set(&mut options, true);
			}

			for PossiblyNegated { enabled, value } in matches
				.get_many::<PossiblyNegated<extensions::Extension>>("extension")
				.unwrap_or_default()
				.copied()
			{
				value.set(&mut options, enabled);
			}
		}

		// Build events in command-line order.
		#[cfg(feature = "compliance")]
		{
			if matches.get_one::<bool>("all_compliance").copied().unwrap_or(false) {
				compliance::Compliance::All.set(&mut options, true);
			}

			if matches.get_one::<bool>("strict_compliance").copied().unwrap_or(false) {
				#[cfg(feature = "extensions")]
				extensions::Extension::All.set(&mut options, false);
			}

			for PossiblyNegated { enabled, value } in matches
				.get_many::<PossiblyNegated<compliance::Compliance>>("compliance")
				.unwrap_or_default()
				.copied()
			{
				value.set(&mut options, enabled);
			}
		}

		// let options = match cli.options() {
		// 	Ok(opts) => opts,
		// 	Err(err) => err.format(&mut Cli::command()).exit(),
		// };

		if cli.expression.is_empty() && cli.file.is_empty() {
			command
				.error(error::ErrorKind::MissingRequiredArgument, "either -e or a file must be given")
				.exit();
		}

		// debug_assert!(
		// 	cli.expression.is_empty() || cli.file.is_empty(),
		// 	"exaclty one of -e or a file mustve been given?"
		// );

		// if !cli.argv.is_empty() && {
		// 	#[cfg(feature = "extensions")]
		// 	{
		// 		!options.extensions.argv
		// 	}
		// 	#[cfg(not(feature = "extensions"))]
		// 	{
		// 		true
		// 	}
		// } {
		// 	Cli::command()
		// 		.error(
		// 			error::ErrorKind::TooManyValues,
		// 			"additional options may not be supplied unless --ext-argv is enabled",
		// 		)
		// 		.exit();
		// }

		Self { options, cli }
	}

	pub fn options(&self) -> &Options {
		&self.options
	}

	pub fn argv(&self) -> impl Iterator<Item = String> {
		self.cli.argv.clone().into_iter()
	}

	pub fn source_iter<'s>(
		&'s self,
	) -> Box<dyn Iterator<Item = std::io::Result<(String, ProgramSource<'s>)>> + 's> {
		if self.cli.expression.is_empty() {
			Box::new(self.cli.file.iter().map(|path| {
				let source = std::fs::read_to_string(path)?;
				Ok((source, ProgramSource::File(path)))
			}))
		} else {
			Box::new(
				// TODO: remove this clone
				self.cli.expression.iter().map(|source| Ok((source.clone(), ProgramSource::ExprFlag))),
			)
		}
	}
}
