use crate::iseq::instruction::Offset;
use crate::iseq::{Context, ISeq, Instruction, Opcode};
use crate::Value;

#[cfg(feature = "stacktrace")]
use crate::parser::{SourceLocation, VariableName};

pub struct Compiler<'src, 'ctx, 'gc, 'path, 'opts> {
	// The code for the program.
	code: Vec<Option<Instruction>>,

	// The execution context the instruction sequence was created within
	context: &'ctx Context<'src, 'gc, 'opts>,

	// Mapping of `code` indexes into the source location, used for printing stacktraces. Only the
	// first bytecode from each line is added.
	#[cfg(feature = "stacktrace")]
	source_lines: std::collections::HashMap<CodeIndex, SourceLocation<'path>>,

	// The names associated with the starting offset for all named blocks
	#[cfg(feature = "stacktrace")]
	named_blocks: std::collections::HashMap<CodeIndex, VariableName<'src>>,

	// for when named blocks isnt working
	_ignored: &'path (),
}

/// The position of an instruction in a program. Used in [`DeferredJump::jump_to`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CodeIndex(usize);

/// Represents a jump that's been deferred---it'll be reified once we know the target destination.
///
/// It's usually used when jumping forward to a location that's yet to be determined.
#[derive(Debug, PartialEq, Eq)] // Not `Clone` or `Copy` so we can't accidentally jump twice.
#[must_use = "not using this will cause UB when Compiler::build is called"]
pub struct DeferredJump {
	from: CodeIndex,
	when: JumpWhen,
}

/// The condition for when to jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpWhen {
	/// Jump only when the topmost element on the stack is truthy. (This'll pop the stack.)
	True,

	/// Jump only when the topmost element on the stack is falsey. (This'll pop the stack.)
	False,

	/// Always jump.
	Always,
}

impl<'src, 'ctx, 'path, 'gc, 'opts> Compiler<'src, 'ctx, 'gc, 'path, 'opts> {
	/// Creates a new [`Compiler`] with the given [`Context`].
	pub fn new(context: &'ctx Context<'src, 'gc, 'opts>) -> Self {
		Self {
			code: Vec::new(),
			context,

			#[cfg(feature = "stacktrace")]
			source_lines: std::collections::HashMap::default(),

			#[cfg(feature = "stacktrace")]
			named_blocks: std::collections::HashMap::default(),

			_ignored: &(),
		}
	}

	/// Finished building the [`ISeq`], and returns it
	///
	/// # Safety
	/// The caller must ensure that the "program" that has been constructed will have exactly one new
	/// value on top of its stack whenever it returns (which is the return value of the program).
	///
	/// Additionally, the caller must enure that all deferred jumps have been resolved.
	pub unsafe fn build(self) -> ISeq<'src, 'ctx, 'gc, 'path, 'opts> {
		#[cfg(debug_assertions)]
		for opcode in &self.code {
			let _ = opcode.expect("deferred jump which was never un-deferred encountered.");
		}

		// SAFETY: we're guaranteed by the caller that all deferred jumps have been jumped to, this
		// there aren't any `None`s left.
		// TODO: transmute or something?
		let code = self.code.into_iter().map(|o| unsafe { o.unwrap_unchecked() }).collect();

		ISeq {
			code,
			context: self.context,
			#[cfg(feature = "stacktrace")]
			source_lines: self.source_lines,
			#[cfg(feature = "stacktrace")]
			named_blocks: self.named_blocks,
			_ignored: &(),
		}
	}

	#[cfg(feature = "extensions")]
	pub fn set_block_name(&mut self, _name: VariableName<'src>) -> Option<VariableName<'src>> {
		todo!() // how do we want to d this? blocks appended to end?
	}

	/// Indicates that a new line of code, located at `loc`, is about to begin.
	///
	/// This should be called exactly once for each new [`SourceLocation`], and only right before
	/// the opcode is inserted. Since [`ISeq`] should never be empty, there should thus always be at
	/// least one (at index 0)
	#[cfg(feature = "stacktrace")]
	pub fn record_source_location(&mut self, loc: crate::parser::SourceLocation<'path>) {
		let old = self.source_lines.insert(self.current_index(), loc);
		debug_assert!(old.is_none(), "already inserted {loc:?} at {old:?}");
	}

	/// Adds a new [`Instruction`] for the given `opcode` with an `offset`.
	///
	/// # Safety
	/// Callers must ensure that opcode [takes an offset](Opcode::takes_offset), and that `offset`
	/// is valid for it.
	///
	/// Additionally, callers must ensure that when this opcode is encountered during [`ISeq`]
	/// execution, there will be enough arguments on the stack for the opcode.
	pub unsafe fn opcode_with_offset(&mut self, opcode: Opcode, offset: Offset) {
		self.code.push(Some(Instruction::new_with_offset(opcode, offset)));
	}

	/// Adds a new [`Instruction`] for the given `opcode`.
	///
	/// # Safety
	/// The opcode must not [take an offset](Opcode::takes_offset).
	///
	/// Additionally, callers must ensure that when this opcode is encountered during [`ISeq`]
	/// execution, there will be enough arguments on the stack for the opcode.
	pub unsafe fn opcode_without_offset(&mut self, opcode: Opcode) {
		self.code.push(Some(Instruction::new_without_offset(opcode)));
	}

	/// Adds a new [`Instruction`] for the given `interrupt`.
	///
	/// # Safety
	/// Callers must ensure that when this interrupt is encountered during [`ISeq`] execution,
	/// there will be enough arguments on the stack for `interrupt`.
	#[cfg(feature = "extensions")]
	pub unsafe fn interupt(&mut self, interrupt: crate::vm::opcode::Interrupt) {
		// SAFETY: `Interrupt` takes an offset, and is `interrupt` by definition. The "enough
		// arguments" part is covered by the caler.
		unsafe {
			self.opcode_with_offset(
				Opcode::Interrupt,
				Offset::new(interrupt as _).expect("all interrupts are right size?"),
			);
		}
	}

	/// Pushes the `value` onto the stack
	pub fn push_constant(&mut self, value: Value<'gc>) {
		let index = self.context.constant_index(value);

		// SAFETY: `PushConstant` takes an offset, the index to a constant is its value, and
		// nothing previously needed to be on the stack.
		unsafe {
			self.opcode_with_offset(
				Opcode::PushConstant,
				Offset::new(index.try_into().unwrap()).expect("index too large?"),
			);
		}
	}

	/// Gets the current index for the program, to be used later with [jumps](DeferredJump::jump_to).
	#[must_use]
	pub fn current_index(&self) -> CodeIndex {
		CodeIndex(self.code.len())
	}

	/// Defers a jump when `when` is complete.
	///
	/// Note that while this itself isn't marked unsafe, calling [`Compiler::build`] without first
	/// calling [`DeferredJump::jump_to`] is undefined behaviour.
	pub fn defer_jump(&mut self, when: JumpWhen) -> DeferredJump {
		let from = self.current_index();
		self.code.push(None);
		DeferredJump { from, when }
	}
}

impl DeferredJump {
	/// Reify `self` by jumping to the current position in `compiler` .
	///
	/// # Panics
	/// Same as [`DeferredJump::jump_to`].
	///
	/// # Safety
	/// Same as [`DeferredJump::jump_to`].
	pub unsafe fn jump_to_current(self, compiler: &mut Compiler<'_, '_, '_, '_, '_>) {
		// SAFETY: Caller guarantees them all
		unsafe {
			self.jump_to(compiler, compiler.current_index());
		}
	}

	/// Reify `self` by jumping to the position `target` in `compiler`.
	///
	/// # Panics
	/// Panics if [the offset](CodeIndex::offset_from) between `from` and `target` doesn't fit
	/// in an [`Offset`].
	///
	/// # Safety
	/// The caller must ensure that `compiler` created `self` (via [`Compiler::defer_jump`])---using
	/// another compiler is undefined.
	///
	/// Additionally, the caller must ensure that `target` is a valid code offset for the program
	/// (i.e. within bounds), as well as when jumping to the `target`, the resulting program
	/// will be well-defined (e.g. not jumping in the middle of an instruction sequence).
	pub unsafe fn jump_to(self, compiler: &mut Compiler<'_, '_, '_, '_, '_>, target: CodeIndex) {
		debug_assert!(compiler.code[self.from.inner()].is_none());

		let opcode = match self.when {
			JumpWhen::True => Opcode::JumpIfTrue,
			JumpWhen::False => Opcode::JumpIfFalse,
			JumpWhen::Always => Opcode::Jump,
		};

		let offset = self.from.offset_from(target).expect("offset too large");
		compiler.code[self.from.inner()] = Some(Instruction::new_with_offset(opcode, offset));
	}
}

impl CodeIndex {
	/// Returns the underlying index
	const fn inner(self) -> usize {
		self.0
	}

	/// Fetches the relative offset between `self` and `other`, such that it can be jumped to
	/// in a program.
	fn offset_from(self, other: CodeIndex) -> Option<Offset> {
		let offset =
			other.inner().checked_signed_diff(self.inner()).expect("todo when can this fail");
		Offset::new(offset.try_into().unwrap())
	}

	/// Increments `self` by one
	pub const fn incr(self) -> Self {
		Self(self.inner() + 1)
	}

	/// Decrements `self` by one
	pub const fn decr(self) -> Self {
		Self(self.inner() - 1)
	}
}
