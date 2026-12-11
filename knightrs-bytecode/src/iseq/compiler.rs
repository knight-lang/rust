use crate::iseq::{Context, ISeq, OpcodeAndOffset};
use crate::parser::SourceLocation;
use crate::parser::VariableName;

pub struct Compiler<'src, 'ctx, 'gc, 'path> {
	// The code for the program.
	code: Vec<Option<OpcodeAndOffset>>,

	// The execution context the instruction sequence was created within
	ctx: &'ctx Context<'src, 'gc>,

	// The name of the sequence, if given
	#[cfg(feature = "named-blocks")] // idk what extension, but something surely? named blocks?
	name: Option<VariableName<'src>>,

	#[cfg(feature = "named-blocks")] // idk what extension, but something surely? named blocks?
	src_location: Option<SourceLocation<'path>>,

	// for when named blocks isnt working
	_ignored: &'path (),
}

impl<'src, 'ctx, 'path, 'gc> Compiler<'src, 'ctx, 'gc, 'path> {
	pub fn new(ctx: &'ctx Context<'src, 'gc>) -> Self {
		Self {
			code: Vec::new(),
			ctx,
			#[cfg(feature = "named-blocks")]
			name: None,
			#[cfg(feature = "named-blocks")]
			src_location: None,
			_ignored: &(),
		}
	}

	pub unsafe fn compile(self) -> ISeq<'src, 'ctx, 'gc, 'path> {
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
			ctx: self.ctx,
			#[cfg(feature = "named-blocks")]
			name: self.name,
			#[cfg(feature = "named-blocks")]
			src_location: self.src_location.expect("src location must be given"),
			_ignored: &(),
		}
	}
}
