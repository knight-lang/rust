use crate::parser::VariableName;
use crate::Value;
use indexmap::IndexSet;
use std::cell::RefCell;

/// The context for all programs: What constants and variables exist
#[derive(Debug, Default)]
pub struct Context<'src, 'gc> {
	variables: RefCell<IndexSet<VariableName<'src>>>,
	constants: RefCell<Vec<Value<'gc>>>,
}

impl<'src, 'gc> Context<'src, 'gc> {
	/// Creates a new empty [`Context`]. This should only be done once per program, as each program
	/// relies on it to be stable
	pub fn new() -> Self {
		Self::default()
	}
}
