use crate::gc::AsValueInner;
use crate::gc::GcRoot;
use crate::iseq::instruction::Offset;
use crate::parser::ParseErrorKind;
use crate::parser::VariableName;
use crate::Gc;
use crate::Options;
use crate::Value;
use indexmap::IndexSet;

/// The context for all programs: What constants and variables exist
#[derive(Debug)]
pub struct Context<'src, 'gc, 'opts> {
	variables: IndexSet<VariableName<'src>>,
	constants: Vec<Value<'gc>>,
	opts: &'opts Options,
	gc: &'gc Gc,
}

/// A type representing a constant in a program.
///
/// Note that a constant may be reused for optimization purposes, but this isn't guaranteed---two
/// `Constant`s that are equivalent means they have the same underlying value, but two underlying
/// values (that are identical) may map to two separate `Constants`. Thus, `Eq` is not derived.
///
/// A [`Constant`] should only ever be used with the [`Context`] that created it---using it with
/// another `Context` will cause `panic!`s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constant(u32);

/// A type representing a variable in a program.
///
/// A [`Variable`] should only ever be used with the [`Context`] that created it---using it with
/// another `Context` will cause `panic!`s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Variable(u32);

impl<'src, 'gc, 'opts> Context<'src, 'gc, 'opts> {
	/// Creates a new empty [`Context`]. This should only be done once per program, as each program
	/// relies on it to be stable
	pub fn new(opts: &'opts Options, gc: &'gc Gc) -> Self {
		Self { variables: IndexSet::new(), constants: Vec::new(), opts, gc }
	}

	/// Gets the garbage collecto associated withthis context
	#[must_use]
	pub fn gc(&self) -> &'gc Gc {
		&self.gc
	}

	/// Returns the unique index correlating to the constant `value`
	pub fn get_constant(&mut self, value: Value<'gc>) -> Constant {
		if let Some((index, _)) = self.constants.iter().enumerate().find(|(_, v)| value == **v) {
			return Constant(index.try_into().unwrap());
		}

		let i = Constant(self.constants.len().try_into().expect("too many constants encountered!"));
		self.constants.push(value);
		i
	}

	pub fn get_constant2<T: AsValueInner>(&mut self, value: GcRoot<'gc, T>) -> Constant {
		// TODO: somehow add the value to `self` withotu always leaking

		let i = Constant(self.constants.len().try_into().expect("too many constants encountered!"));
		self.constants.push(unsafe { value.assume_used() });
		i
		todo!()
		// if let Some((index, _)) = self.constants.iter().enumerate().find(|(_, v)| value == **v) {
		// 	return Constant(index.try_into().unwrap());
		// }

		// let i = Constant(self.constants.len().try_into().expect("too many constants encountered!"));
		// self.constants.push(value);
		// i
	}

	/// Returns the unique index correlating to the variable `name`
	pub fn get_variable(&mut self, name: VariableName<'src>) -> Result<Variable, ParseErrorKind> {
		if let Some(index) = self.variables.get_index_of(&name) {
			return Ok(Variable(index.try_into().unwrap()));
		}

		let index =
			Variable(self.variables.len().try_into().expect("too many variables encountered!"));

		#[cfg(feature = "compliance")]
		if self.opts.compliance.variable_count && index.0 as usize > crate::vm::MAX_VARIABLE_COUNT {
			return Err(ParseErrorKind::TooManyVariables);
		}

		#[cfg(not(feature = "compliance"))]
		let _ = self.opts; // prevent unused warning

		self.variables.insert(name);
		Ok(index)
	}
}

impl From<Constant> for Offset {
	fn from(constant: Constant) -> Self {
		// SAFETY: `u32` will always fit within `i64`
		unsafe { Offset::new_unchecked(constant.0 as i64) }
	}
}

impl From<Variable> for Offset {
	fn from(variable: Variable) -> Self {
		// SAFETY: `u32` will always fit within `i64`
		unsafe { Offset::new_unchecked(variable.0 as i64) }
	}
}
