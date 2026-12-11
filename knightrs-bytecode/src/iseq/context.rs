use crate::parser::ParseErrorKind;
use crate::parser::VariableName;
use crate::Options;
use crate::Value;
use indexmap::IndexSet;
use std::cell::RefCell;

/// The context for all programs: What constants and variables exist
#[derive(Debug)]
pub struct Context<'src, 'gc, 'opts> {
	variables: RefCell<IndexSet<VariableName<'src>>>,
	constants: RefCell<Vec<Value<'gc>>>,
	opts: &'opts Options,
}

impl<'src, 'gc, 'opts> Context<'src, 'gc, 'opts> {
	/// Creates a new empty [`Context`]. This should only be done once per program, as each program
	/// relies on it to be stable
	pub fn new(opts: &'opts Options) -> Self {
		Self { variables: RefCell::default(), constants: RefCell::default(), opts }
	}

	/// Returns the unique index correlating to the constant `value`
	pub fn constant_index(&self, value: Value<'gc>) -> usize {
		let mut consts = self.constants.borrow_mut();

		if let Some((index, _)) = consts.iter().enumerate().find(|(_, v)| value == **v) {
			index
		} else {
			let i = consts.len();
			consts.push(value);
			i
		}
	}

	/// Returns the unique index correlating to the variable `name`
	pub fn variable_index(&mut self, name: VariableName<'src>) -> Result<usize, ParseErrorKind> {
		let mut vars = self.variables.borrow_mut();

		if let Some(index) = vars.get_index_of(&name) {
			return Ok(index);
		}

		let index = vars.len();

		#[cfg(feature = "compliance")]
		if self.opts.compliance.variable_count && index > crate::vm::MAX_VARIABLE_COUNT {
			return Err(ParseErrorKind::TooManyVariables);
		}

		#[cfg(not(feature = "compliance"))]
		let _ = self.opts; // prevent unused warning

		vars.insert(name);
		Ok(index)
	}
}
