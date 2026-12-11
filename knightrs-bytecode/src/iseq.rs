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

	#[cfg(feature = "named-blocks")]
	src_location: SourceLocation<'path>,

	_ignored: &'path (), // for when named blocks is disabled
}

impl<'src, 'ctx, 'gc, 'path, 'opts> ISeq<'src, 'ctx, 'gc, 'path, 'opts> {
	pub fn compiler(
		context: &'ctx Context<'src, 'gc, 'opts>,
	) -> Compiler<'src, 'ctx, 'gc, 'path, 'opts> {
		Compiler::new(context)
	}
}
