#![cfg_attr(debug_assertions, allow(unused))]

mod compiler;
mod context;
mod instruction;
mod opcode;

use crate::parser::{SourceLocation, VariableName};
use compiler::Compiler;
use context::Context;
use instruction::Instruction;
use opcode::Opcode;

pub struct ExecutionContext {
	// contains variables, the stack, etc
}

/// An instruction sequence: A piece of code to be executed.
pub struct ISeq<'src, 'ctx, 'gc, 'path, 'opts> {
	// The code for the program.
	code: Box<[Instruction]>,

	// The execution context the instruction sequence was created within
	context: &'ctx Context<'src, 'gc, 'opts>,

	// The name of the sequence, if given
	#[cfg(feature = "named-blocks")]
	name: Option<VariableName<'src>>,

	// Lines corresponding to offsets into the instruction sequence
	#[cfg(feature = "stacktrace")]
	source_lines: std::collections::HashMap<compiler::CodeIndex, SourceLocation<'path>>,

	_ignored: &'path (), // for when stacktrace is disabled
}

impl<'src, 'ctx, 'gc, 'path, 'opts> ISeq<'src, 'ctx, 'gc, 'path, 'opts> {
	pub fn compiler(
		context: &'ctx Context<'src, 'gc, 'opts>,
	) -> Compiler<'src, 'ctx, 'gc, 'path, 'opts> {
		Compiler::new(context)
	}
}
