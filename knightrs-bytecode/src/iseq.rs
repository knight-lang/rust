mod compiler;
pub mod context;
mod instruction;
mod opcode;

pub use compiler::{CodeIndex, Compiler};
use context::Context;
use instruction::Instruction;
use opcode::Opcode;

#[cfg(feature = "stacktrace")]
use crate::parser::VariableName;

#[cfg(feature = "stacktrace")]
use crate::span::{Lineno, ProgramSource, Span};

pub struct ExecutionContext {
	// contains variables, the stack, etc
}

/// An Instruction Sequence, the basic unit of compiled code in a Knight program.
///
/// Generally, a single Knight program is equivalent to a single `ISeq` ([`Block`]s are actually
/// embedded directly in the code---starting the first [`Opcode::Return`]). However, when extensions
/// such as `EVAL` or `USE` are in play, a single Knight program can actually have multiple `ISeq`s
/// at the same time---each one representing a distinct piece of compiled code.
///
/// Since multiple `ISeq`s have to all agree on the indexes of variables (among other things), all
/// instruction sequences constructed from the same program have to all use the same [`Context`].
/// are present, a [`Context`] is required; this context should be shared between all `ISeq`
#[cfg_attr(debug_assertions, allow(unused))]
pub struct ISeq<'src, 'ctx, 'gc, 'path, 'opts> {
	// The code for the program.
	code: Vec<Instruction>, // vec so no need to reallocate when created

	// The execution context the instruction sequence was created within
	context: &'ctx Context<'src, 'gc, 'opts>,

	#[cfg(feature = "stacktrace")]
	source: ProgramSource<'path>,

	// Lines corresponding to offsets into the instruction sequence
	#[cfg(feature = "stacktrace")]
	source_lines: std::collections::HashMap<CodeIndex, Lineno>,

	// The names associated with the starting offset for all named blocks defined in the ISeq.
	#[cfg(feature = "stacktrace")]
	named_blocks: std::collections::HashMap<CodeIndex, VariableName<'src>>,

	_ignored: &'path (), // for when stacktrace is disabled
}

impl<'src, 'ctx, 'gc, 'path, 'opts> ISeq<'src, 'ctx, 'gc, 'path, 'opts> {
	/// Creates a new compiler for this instruction sequence.
	pub fn compiler(
		context: &'ctx Context<'src, 'gc, 'opts>,
	) -> Compiler<'src, 'ctx, 'gc, 'path, 'opts> {
		Compiler::new(context)
	}

	/// Gets the source location of the opcode located at `index`.
	///
	/// If it doesn't directly map on to a known index, `span_at` works backwards until one is
	/// found (and index `0` is guaranteed to always exist).
	#[cfg(feature = "stacktrace")]
	pub fn span_at(&self, mut index: CodeIndex) -> Span<'path> {
		debug_assert!(self.source_lines.get(&CodeIndex::default()).is_some(), "missing index 0?");

		loop {
			// Note that this will never go below zero, as the first line is always recorded
			if let Some(&lineno) = self.source_lines.get(&index) {
				return Span::new(self.source, lineno);
			}

			index = index.decr();
		}
	}
}
