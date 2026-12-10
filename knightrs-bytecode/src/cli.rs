#![allow(clippy::doc_markdown, reason = "doc comments are actually --help usages")]
use std::path::PathBuf;

mod feature;
use feature::Feature;

use clap::{error, CommandFactory, Parser};
use knightrs_bytecode::{parser::source_location::ProgramSource, strings::Encoding, Options};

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

#[derive(Parser, Debug)]
#[command(
	version,
	about,
	long_about = None,
	long_version = VERSION_STRING,
	disable_version_flag = true,
	override_usage = concat!(clap::crate_name!(), " [OPTIONS] (-e 'EXPRESSION' | -f 'FILE') [ARGS]...")
)]
struct Cli {
	/// The expression to execute; multiple may be provided, and are run in-order.
	///
	/// Mutually exclusive with `file`.
	#[arg(short, long, overrides_with = "file", allow_hyphen_values = true)]
	expression: Vec<String>,

	/// The list of files to read programs from. Mutually exclusive with `-e`.
	#[arg(short, long)]
	file: Vec<PathBuf>,

	/// Additional arguments
	#[arg(trailing_var_arg = true)]
	argv: Vec<String>,

	// /// Displays the version
	// #[arg(long, action = ArgAction::Version)]
	// version: bool,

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
	encoding: Encoding,

	/// Enable the specified feature(s). If both enabled and disabled, disabling wins.
	#[arg(
		short = 'E',
		long,
		value_enum,
		value_delimiter = ',',
		// hide_possible_values = true,
		value_name = "FEATURE"
	)]
	enable: Vec<Feature>,

	/// Disable the specified feature(s). If both enabled and disabled, disabling wins.
	#[arg(
		short = 'D',
		long,
		value_enum,
		value_delimiter = ',',
		// hide_possible_values = true,
		value_name = "FEATURE"
	)]
	disable: Vec<Feature>,

	/// Enable all compliance features
	///
	/// Shorthand for `--enable=compliance`
	#[cfg(feature = "compliance")]
	#[arg(short, long)]
	compliance: bool,

	/// Enable all compliance features, and disables all non-compliant options.
	#[cfg(feature = "compliance")]
	#[arg(short = 'C', long)]
	strict_compliance: bool,

	/// Enable all extension features
	///
	/// Shorthand for `--enable=extensions`
	#[cfg(feature = "extensions")]
	#[arg(short = 'x', long)]
	extensions: bool,

	/// Enable all debugging features
	///
	/// Shorthand for `--enable=extensions`
	#[cfg(feature = "debugger")]
	#[arg(short, long)]
	debug: bool,

	/// Turn on all debugging features for `knightrs-bytecode` itself; this is an unstable flag
	#[cfg(feature = "yydebug")]
	#[arg(short, long)]
	yydebug: bool,
}

pub struct CliOpts {
	options: Options,
	cli: Cli,
}

impl CliOpts {
	pub fn from_argv() -> Self {
		let cli = Cli::parse();

		let mut options = Options::default();

		// Process shorthand flags first
		#[cfg(feature = "extensions")]
		if cli.extensions {
			Feature::Extensions.set(&mut options, true);
		}

		#[cfg(feature = "compliance")]
		if cli.compliance || cli.strict_compliance {
			Feature::Compliance.set(&mut options, true);
		}

		#[cfg(feature = "debugger")]
		if cli.debug {
			Feature::Debugger.set(&mut options, true);
		}

		#[cfg(feature = "yydebug")]
		if cli.yydebug {
			Feature::YYDebug.set(&mut options, true);
		}

		// Process `enable` and `disable` flags explicitly
		for feature in &cli.enable {
			feature.set(&mut options, true);
		}

		for feature in &cli.disable {
			feature.set(&mut options, false);
		}

		// Handle strict compliance
		#[cfg(feature = "compliance")]
		if cli.strict_compliance {
			options.encoding = knightrs_bytecode::strings::Encoding::Knight;

			#[cfg(feature = "extensions")]
			Feature::Extensions.set(&mut options, false);
		}

		// Now check for `-e` or `-f`
		if cli.expression.is_empty() && cli.file.is_empty() {
			Cli::command()
				.error(error::ErrorKind::MissingRequiredArgument, "either -e or a file must be given")
				.exit();
		}

		if !cli.argv.is_empty() && {
			#[cfg(feature = "extensions")]
			{
				!options.extensions.argv
			}
			#[cfg(not(feature = "extensions"))]
			{
				true
			}
		} {
			Cli::command()
				.error(
					error::ErrorKind::TooManyValues,
					"additional options may not be supplied unless --ext-argv is enabled",
				)
				.exit();
		}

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
