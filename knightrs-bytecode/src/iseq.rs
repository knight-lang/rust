#![cfg_attr(debug_assertions, allow(unused))]

mod compiler;
mod context;
mod instruction;
mod opcode;

use crate::parser::{SourceLocation, VariableName};
use compiler::Compiler;
use context::Context;
use instruction::Instruction;

pub struct ExecutionContext {
	// contains variables, the stack, etc
}

/// An instruction sequence: A piece of code to be executed.
pub struct ISeq<'src, 'ctx, 'gc, 'path> {
	// The code for the program.
	code: Box<[Instruction]>,

	// The execution context the instruction sequence was created within
	ctx: &'ctx Context<'src, 'gc>,

	// The name of the sequence, if given
	#[cfg(feature = "named-blocks")]
	name: Option<VariableName<'src>>,

	#[cfg(feature = "named-blocks")]
	src_location: SourceLocation<'path>,

	_ignored: &'path (), // for when named blocks is disabled
}

impl<'src, 'ctx, 'gc, 'path> ISeq<'src, 'ctx, 'gc, 'path> {
	pub fn compiler(ctx: &'ctx Context<'src, 'gc>) -> Compiler<'src, 'ctx, 'gc, 'path> {
		Compiler::new(ctx)
	}
}
