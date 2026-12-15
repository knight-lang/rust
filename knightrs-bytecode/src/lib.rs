#![allow(clippy::module_inception)] // False-positives on `mod.rs`, and this is how i made it honestly.
#![allow(clippy::missing_safety_doc)] // I need to add them in...
#![cfg_attr(debug_assertions, allow(deprecated))] // allow our own deprecated stuff while debugging
#![warn(unsafe_op_in_unsafe_fn)]
//! The Knight Programming language in Rust
//!
//! # Compliance
//! This implementation of Knight strives to catch *all* forms of undefined behaviour according to
//! the Knight spec. There are many `*_unvalidated` functions (particularly `new_unvalidated`) on
//! types throughout this crate that do not validate their arguments for compliance to the Knight
//! specs. While calling these with arguments that aren't compliant is not undefined behaviour in
//! rust, it can cause forms of Knight undefined behaviour to go uncaught (and potentially panic
//! the program).
//!
//! As such, callers to these functions should ensure that either their arguments are compliant
//! under even the strictest of Knight specs, or that the [`Options`] that are enabled allow for
//! the constructed type. Each `*_unvalidated` function will have a `# Compliance` section with
//! details.

#[macro_use]
extern crate thiserror;

extern crate static_assertions as sa;

macro_rules! bug_unchecked {
	($($body:tt)+) => {
		if cfg!(debug_assertions) {
			bug!($($body)+);
		} else {
			::std::hint::unreachable_unchecked();
		}
	}
}

macro_rules! bug {
	($fmt:literal $($rest:tt)*) => {
		unreachable!(concat!("[BUG] ", $fmt) $($rest)*)
	}
}

mod container;
pub mod env;
pub mod error;
pub mod gc;
pub mod iseq;
pub mod options;
pub mod parser;
pub mod parser2;
pub mod program;
pub mod span;
pub mod strings;

pub mod value;

pub mod vm;
pub use env::Environment;
pub use error::{Error, Result};
pub use gc::Gc;
pub use options::Options;
pub use value::Value;
