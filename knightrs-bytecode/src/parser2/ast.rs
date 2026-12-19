use crate::iseq::context::{Constant, Context, Variable};
use crate::parser::ParseErrorKind;
use crate::parser2::{Parser, Result};
use crate::span::Span;
use crate::value::{Integer, KnString};
use crate::Value;

#[derive(Debug)]
pub struct Ast<'path> {
	pub kind: AstKind<'path>,
	pub span: Span<'path>,
}

#[derive(Debug)]
pub enum AstKind<'path> {
	Literal(Constant),
	Variable(Variable),

	And(Box<Ast<'path>>, Box<Ast<'path>>),
}

impl<'path> Ast<'path> {
	/// Parses a number out from `parser`, or returns `None` if there is no number at the start.
	///
	/// This normally just parses Integers, but can also parse floats if the extension is enabled.
	pub fn parse_number(
		parser: &mut Parser<'_, 'path, '_>,
		ctx: &mut Context<'_, '_, '_>,
	) -> Result<'path, Option<Self>> {
		let span = parser.stream().span();

		let Some(digits) = parser.stream_mut().take_while(|c| c.is_ascii_digit()) else {
			return Ok(None);
		};

		#[cfg(feature = "extensions")]
		if parser.opts().extensions.types.floats && parser.stream.peek().is_some_and(|c| c == '.') {
			todo!("float extensions");
		}

		let int = Integer::parse_from_str(digits.as_str(), parser.opts())
			.map_err(|_| parser.stream.error(ParseErrorKind::IntegerLiteralOverflow))?;

		Ok(Some(Self { span, kind: AstKind::Literal(ctx.get_constant(int.into())) }))
	}

	/// Parses a string out from `parser`, or returns `None` if there's no string at the start.
	///
	/// This normally just parses `'...'` and `"..."` literals, but will also parse out
	/// the extensions `X"..."` and `X'...'` if enabled.
	pub fn parse_string(
		parser: &mut Parser<'_, 'path, '_>,
		ctx: &mut Context<'_, '_, '_>,
	) -> Result<'path, Option<Self>> {
		#[cfg(feature = "extensions")]
		if parser.opts().extensions.syntax.string_interpolation && parser.stream().starts_with("X\"")
			|| parser.stream().starts_with("X\'")
		{
			todo!("string string interpolation");
		}

		let Some(quote) = parser.stream_mut().advance_if(|c| c == '\'' || c == '\"') else {
			return Ok(None);
		};

		let span = parser.stream().span();

		// empty stings are allowed to exist
		let contents = parser.stream_mut().take_while(|c| c != quote).unwrap_or_default();

		if parser.stream_mut().advance_if(quote).is_none() {
			return Err(ParseErrorKind::MissingEndingQuote(*quote).error(span));
		}

		let string = KnString::from_knstr(contents, ctx.gc());

		let constant = ctx.gc().pause_for(|| {
			ctx.get_constant(
				// SAFETY: gc is paused, so it wont be collected
				unsafe { string.assume_used().into() },
			)
		});

		Ok(Some(Self { span, kind: AstKind::Literal(constant) }))
	}

	// pub fn parse_variable(
	// 	parser: &mut Parser<'_, 'path, '_>,
	// 	ctx: &mut Context<'_, '_, '_>,
	// ) -> Result<'path, Option<Self>> {
	// 	let Some(quote) = parser.stream_mut().advance_if(|c| c == '\'' || c == '\"') else {
	// 		return Ok(None);
	// 	};
	// }
}

// impl Ast<'src, 'path, 'gc>
// pub enum AstInner<'s, 'p, 'gc> {
// 	Literal(Value<'gc>),
// 	Variable(VariableName<'s>),
// 	Then(Vec<Ast<'s, 'p, 'gc>>),
// 	Block(Box<Ast<'s, 'p, 'gc>>),

// 	SimpleAssign(VariableName<'s>, Box<Ast<'s, 'p, 'gc>>),
// 	And(Box<Ast<'s, 'p, 'gc>>, Box<Ast<'s, 'p, 'gc>>),
// 	Or(Box<Ast<'s, 'p, 'gc>>, Box<Ast<'s, 'p, 'gc>>),
// 	If(Box<Ast<'s, 'p, 'gc>>, Box<Ast<'s, 'p, 'gc>>, Box<Ast<'s, 'p, 'gc>>),
// 	While(Box<Ast<'s, 'p, 'gc>>, Box<Ast<'s, 'p, 'gc>>),

// 	SimpleOpcode(Opcode, Vec<Ast<'s, 'p, 'gc>>),
// 	Custom(Box<dyn Compilable<'s, 'p, 'gc>>),
// }

// unsafe impl<'s, 'p, 'gc> Compilable<'s, 'p, 'gc> for Ast<'s, 'p, 'gc> {
// 	fn compile(
// 		self,
// 		compiler: &mut Compiler<'s, 'p, 'gc>,
// 		opts: &Options,
// 	) -> Result<(), ParseError<'p>> {
// 		match self.inner {
// 			AstInner::Literal(value) => {
// 				compiler.push_constant(value);
// 				Ok(())
// 			}
// 			AstInner::Variable(var) => (var, self.location).compile(compiler, opts),
// 			AstInner::Then(stmts) => {
// 				let mut stmts = stmts.into_iter();
// 				// TODO: check for simple assign
// 				stmts.next().unwrap().compile(compiler, opts)?;
// 				for stmt in stmts {
// 					unsafe { compiler.opcode_without_offset(Opcode::Pop) }
// 					stmt.compile(compiler, opts)?;
// 				}
// 				Ok(())
// 			}
// 			AstInner::SimpleOpcode(op, args) => {
// 				for arg in args {
// 					arg.compile(compiler, opts)?;
// 				}
// 				// safety: todo
// 				unsafe {
// 					compiler.opcode_without_offset(op);
// 				}
// 				Ok(())
// 			}

// 			AstInner::Block(value) => {
// 				todo!();
// 			}

// 			AstInner::SimpleAssign(name, value) => {
// 				value.compile(compiler, opts)?;
// 				unsafe {
// 					compiler.set_variable(name, opts);
// 				}
// 				Ok(())
// 			}
// 			AstInner::And(left, right) => {
// 				left.compile(compiler, opts)?;
// 				unsafe {
// 					compiler.opcode_without_offset(Opcode::Dup);
// 				}
// 				let end = compiler.defer_jump(JumpWhen::False);
// 				unsafe {
// 					// delete the value we dont want
// 					compiler.opcode_without_offset(Opcode::Pop);
// 				}
// 				right.compile(compiler, opts)?;
// 				unsafe {
// 					end.jump_to_current(compiler);
// 				}
// 				Ok(())
// 			}
// 			AstInner::Or(left, right) => {
// 				left.compile(compiler, opts)?;
// 				unsafe {
// 					compiler.opcode_without_offset(Opcode::Dup);
// 				}
// 				let end = compiler.defer_jump(JumpWhen::True);
// 				unsafe {
// 					// delete the value we dont want
// 					compiler.opcode_without_offset(Opcode::Pop);
// 				}
// 				right.compile(compiler, opts)?;
// 				unsafe {
// 					end.jump_to_current(compiler);
// 				}
// 				Ok(())
// 			}

// 			AstInner::If(cond, iftrue, iffalse) => {
// 				cond.compile(compiler, opts)?;
// 				let to_false = compiler.defer_jump(JumpWhen::False);
// 				iftrue.compile(compiler, opts)?;
// 				let to_end = compiler.defer_jump(JumpWhen::Always);
// 				unsafe {
// 					to_false.jump_to_current(compiler);
// 				}
// 				iffalse.compile(compiler, opts)?;
// 				unsafe {
// 					to_end.jump_to_current(compiler);
// 				}
// 				Ok(())
// 			}

// 			AstInner::While(cond, body) => {
// 				let while_start = compiler.jump_index();

// 				cond.compile(compiler, opts)?;
// 				let deferred = compiler.defer_jump(JumpWhen::False);
// 				compiler.loops.push((while_start, vec![deferred]));

// 				body.compile(compiler, opts)?;
// 				unsafe {
// 					compiler.opcode_without_offset(Opcode::Pop);
// 					compiler.jump_to(JumpWhen::Always, while_start);
// 				}

// 				// jump all `break`s to the end
// 				for deferred in compiler.loops.pop().unwrap().1 {
// 					unsafe {
// 						deferred.jump_to_current(compiler);
// 					}
// 				}
// 				compiler.push_constant(crate::Value::NULL);
// 				Ok(())
// 			}
// 			AstInner::Custom(custom) => todo!(), //custom.compile(compiler, opts),
// 		}
// 	}
// }
