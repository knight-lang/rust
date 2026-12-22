use crate::gc::GcRoot;
use std::io;

use crate::gc::Gc;
use crate::options::Options;
use crate::value::{Integer, KnString};
use rand::{rngs::StdRng, Rng, SeedableRng};
use std::fmt::{self, Debug, Formatter};

pub struct Environment<'gc> {
	opts: Options,
	rng: StdRng,
	gc: &'gc Gc,
}

impl Debug for Environment<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		write!(f, "Environment")
	}
}

impl<'gc> Environment<'gc> {
	pub fn new(opts: Options, gc: &'gc Gc) -> Self {
		// TODO: allow `rng` to be supplied by callers
		Self { opts, rng: StdRng::from_entropy(), gc }
	}

	#[must_use]
	pub fn opts(&self) -> &Options {
		&self.opts
	}

	#[must_use]
	pub fn gc(&self) -> &'gc Gc {
		self.gc
	}

	pub fn prompt(&mut self) -> crate::Result<Option<GcRoot<'gc, KnString<'gc>>>> {
		let mut line = String::new();
		let amnt = std::io::stdin()
			.read_line(&mut line)
			.map_err(|err| crate::Error::IoError { func: "PROMPT", err })?;

		if amnt == 0 {
			return Ok(None);
		}

		if cfg_select! {
			feature = "older_knight_versions" => self.opts.version < crate::options::Version::V4_0_0a,
			_ => true
		} {
			if line.ends_with('\n') {
				line.pop();
			}

			if cfg_select! {
				feature = "older_knight_versions" => self.opts.version == crate::options::Version::V2_0_1,
				_ => false
			} {
				while line.ends_with('\r') {
					line.pop();
				}
			} else if line.ends_with('\r') {
				line.pop();
			}
		}

		Ok(Some(KnString::new(line, self.opts(), self.gc())?))
	}

	pub fn output(&mut self) -> impl io::Write {
		// TODO: eventually allow for capturing output within Knight programs
		std::io::stdout()
	}

	#[cold] // Don't inline the big function, as it always exits the program.
	pub fn quit(&mut self, status: Integer) -> crate::Result<std::convert::Infallible> {
		let status = i32::try_from(status.inner()).map_err(|_| {
			crate::value::integer::IntegerError::DomainError("QUIT: exit status too large")
		})?;

		#[cfg(feature = "compliance")]
		if self.opts.compliance.check_quit_status_codes && !(0..=127).contains(&status) {
			// TODO: Mauybe have a custom error for this?
			return Err(
				crate::value::integer::IntegerError::DomainError("QUIT: not in bounds").into(),
			);
		}

		// Flush stdout, as Knight 3.1 requires
		std::io::Write::flush(&mut self.output())
			.map_err(|err| crate::Error::IoError { func: "QUIT", err })?;

		#[cfg(feature = "embedded")]
		if self.opts.embedded.dont_exit_when_quitting {
			return Err(crate::Error::Exit(status));
		}

		std::process::exit(status);
	}

	#[cfg(feature = "extensions")]
	pub fn seed_random(&mut self, seed: Integer) {
		self.rng = StdRng::seed_from_u64(seed.inner() as u64);
	}

	pub fn random(&mut self) -> crate::Result<Integer> {
		let min = match () {
			#[cfg(feature = "extensions")]
			() if self.opts.extensions.breaking.random_can_be_negative => Integer::min(&self.opts).inner(),
			() => 0,
		};

		let max = match () {
			#[cfg(feature = "compliance")]
			() if self.opts.compliance.limit_rand_range => 0x7FFF,
			() => Integer::max(&self.opts).inner(),
		};

		// We can do `new_unvalidated` as we clamp the min/max based on compliance.
		Ok(Integer::new_unvalidated_unchecked(self.rng.gen_range(min..=max)))
	}

	#[cfg(feature = "extensions")]
	pub fn system(
		&mut self,
		cmd: &crate::strings::KnStr,
	) -> crate::Result<GcRoot<'gc, KnString<'gc>>> {
		use std::process::{Command, Stdio};

		let output = Command::new("/bin/sh")
			.arg("-c")
			.arg(cmd.as_str())
			.stdin(Stdio::inherit())
			.output()
			.expect("TODO: convert the error");

		let output = KnString::new(
			String::from_utf8(output.stdout).expect("TODO: handle the utf-8 error"),
			&self.opts,
			self.gc,
		)?;

		Ok(output)
	}
}
