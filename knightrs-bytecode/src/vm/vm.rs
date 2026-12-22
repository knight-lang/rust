use crate::gc::GarbageCollected;
#[cfg(feature = "extensions")]
use crate::vm::opcode::Interrupt;
use std::cmp::Ordering;

#[cfg(any(feature = "stacktrace", feature = "extensions"))]
use crate::parser::VariableName;
#[cfg(any(feature = "stacktrace", feature = "extensions"))]
use std::collections::HashMap;

use super::{Opcode, RuntimeError};
use crate::program::{JumpIndex, Program};
use crate::value::{Block, List, ToBoolean, ToInteger, ToKnString, Value};
use crate::{Environment, Error};

#[derive(Debug)]
pub struct Vm<'prog, 'src, 'path, 'env, 'gc> {
	program: &'prog Program<'src, 'path, 'gc>,
	env: &'env mut Environment<'gc>,
	current_index: usize,
	stack: Vec<Value<'gc>>,

	#[cfg(feature = "check-variables")]
	variables: Box<[Option<Value<'gc>>]>,

	#[cfg(not(feature = "check-variables"))]
	variables: Box<[Value<'gc>]>,

	#[cfg(feature = "stacktrace")]
	callstack: Vec<usize>,

	#[cfg(all(not(feature = "stacktrace"), feature = "compliance"))]
	callstack_len: usize,

	#[cfg(feature = "stacktrace")]
	known_blocks: HashMap<usize, VariableName<'src>>,

	#[cfg(feature = "extensions")]
	dynamic_variables: HashMap<VariableName<'static>, Value<'gc>>,
}

impl<'prog, 'src, 'path, 'env, 'gc> Vm<'prog, 'src, 'path, 'env, 'gc> {
	pub fn new(program: &'prog Program<'src, 'path, 'gc>, env: &'env mut Environment<'gc>) -> Self {
		Self {
			program,
			env,
			current_index: 0,
			stack: Vec::new(),

			#[cfg(feature = "check-variables")]
			variables: vec![None; program.num_variables()].into(),

			#[cfg(not(feature = "check-variables"))]
			variables: vec![Value::NULL; program.num_variables()].into(),

			#[cfg(feature = "stacktrace")]
			callstack: Vec::new(),

			#[cfg(all(not(feature = "stacktrace"), feature = "compliance"))]
			callstack_len: 0,

			#[cfg(feature = "stacktrace")]
			known_blocks: HashMap::default(),

			#[cfg(feature = "extensions")]
			dynamic_variables: HashMap::default(),
		}
	}

	pub unsafe fn mark(&self) {
		unsafe {
			self.program.mark();
		}

		for value in self.stack.iter() {
			unsafe {
				value.mark();
			}
		}

		#[allow(clippy::manual_flatten)]
		for var in self.variables.iter() {
			#[cfg(feature = "check-variables")]
			if let Some(value) = var {
				unsafe {
					value.mark();
				}
			}

			#[cfg(not(feature = "check-variables"))]
			unsafe {
				var.mark();
			}
		}

		#[cfg(feature = "extensions")]
		for value in self.dynamic_variables.values() {
			unsafe {
				value.mark();
			}
		}
	}

	pub fn run_entire_program(
		&mut self,
		argv: impl IntoIterator<Item = String>,
	) -> crate::Result<Value<'gc>> {
		#[cfg(feature = "extensions")]
		if self.env.opts().extensions.argv {
			let mut first = true;
			self.env.gc().pause();
			let argv = argv
				.into_iter()
				.skip_while(|ele| {
					if first {
						first = false;
						ele == "--"
					} else {
						false
					}
				})
				.map(|str| {
					crate::value::KnString::new(str, self.env.opts(), self.env.gc())
						.map(|string| unsafe { string.assume_used() }.into())
				})
				.collect::<Result<Vec<_>, _>>()?;

			let argv = List::new(argv, self.env.opts(), self.env.gc())
				.map(|l| unsafe { l.assume_used() }.into())?;

			// SAFETY: if extensions are enabled, argv is always added, regardless of whether or not it
			// was specified, so this is valid. Also, TODO: make sure `VALUE`, when implemented, fails
			// for undefined variables on `argv` if argv isn't set
			debug_assert_ne!(self.variables.len(), 0);
			unsafe {
				self.set_variable(crate::program::Compiler::ARGV_VARIABLE_INDEX, argv);
			}
			self.env.gc().unpause();
		}

		#[cfg(not(feature = "extensions"))]
		let _ = argv;

		self.run_entire_program_without_argv()
	}

	pub fn run_entire_program_without_argv(&mut self) -> crate::Result<Value<'gc>> {
		self.run(Block::new(JumpIndex(0)))
	}

	pub fn run(&mut self, block: Block) -> crate::Result<Value<'gc>> {
		// Save previous index
		let index = self.current_index;

		#[cfg(feature = "stacktrace")]
		self.callstack.push(self.current_index);

		#[cfg(all(not(feature = "stacktrace"), feature = "compliance"))]
		{
			self.callstack_len += 1;
		}

		// Used for debugging later
		#[cfg(debug_assertions)]
		let stack_len = self.stack.len();

		// Actually call the function
		self.current_index = block.inner().0;
		let result = self.run_inner();

		// Add the stacktrace to the lsit
		#[cfg(feature = "stacktrace")]
		let result = match result {
			Ok(ok) => Ok(ok),
			Err(todo @ crate::Error::Stacktrace(_)) => Err(todo),
			Err(err) => Err(crate::Error::Stacktrace(self.error(err).to_string())),
		};

		#[cfg(feature = "stacktrace")]
		{
			let result = self.callstack.pop();
			debug_assert_eq!(result, Some(index));
		}

		#[cfg(all(not(feature = "stacktrace"), feature = "compliance"))]
		{
			self.callstack_len -= 1;
		}

		#[cfg(debug_assertions)]
		if result.is_ok() {
			debug_assert_eq!(stack_len, self.stack.len(), "{result:?}");
		}

		self.current_index = index;

		result
	}

	pub fn error(&mut self, err: crate::Error) -> RuntimeError<'_, '_> {
		RuntimeError {
			err,
			#[cfg(feature = "stacktrace")]
			stacktrace: self.stacktrace(),
			_ignored: (&(), &()),
		}
	}

	#[cfg(feature = "stacktrace")]
	#[must_use]
	pub fn stacktrace(&self) -> crate::vm::stacktrace::Stacktrace<'_, 'path> {
		use crate::vm::stacktrace::{Callsite, Stacktrace};

		Stacktrace::new(self.callstack.iter().map(|&idx| {
			let loc = self.program.span_at(idx);
			Callsite::new(self.block_name_at(idx), loc)
		}))
	}

	#[cfg(feature = "stacktrace")]
	fn block_name_at(&self, mut idx: usize) -> Option<VariableName<'_>> {
		while idx != 0 {
			if let Some(name) = self.known_blocks.get(&idx) {
				return Some(name.clone());
			}

			idx -= 1;
		}

		None
	}

	fn run_inner(&mut self) -> crate::Result<Value<'gc>> {
		#[cfg(not(feature = "stacktrace"))]
		let mut jumpstack = Vec::new();

		loop {
			// SAFETY: all programs are well-formed, so we know the current index is in bounds.
			let (opcode, offset) = unsafe { self.program.opcode_at(self.current_index) };

			#[cfg(feature = "yydebug")]
			if self.env.opts().debugger.print_opcodes {
				eprintln!("[{:5?}:{opcode:16?}] {:?} ({:?})", self.current_index, offset, self.stack);
			}

			#[cfg(feature = "debugger")]
			let sl = self.program.span_at(self.current_index);

			self.current_index += 1;

			// Pop the arguments off the stack. The remaining arguments are in `spare_capacity_mut`.
			// This does mean that we cannot modify `self.stack` until we've interacted with all the
			// individual arguments.
			debug_assert!(opcode.arity() <= self.stack.len());
			unsafe { self.stack.set_len(self.stack.len() - opcode.arity()) };
			let args = self.stack.spare_capacity_mut();

			macro_rules! dprint {
				($fmt:expr $(, $arg:expr)*) => {
					#[cfg(feature = "debugger")]
					if self.env.opts().debugger.print_each_line {
						eprint!("+ {sl}: ");
						eprintln!($fmt $(, $arg)*);
					}
				};
			}

			// Get the last argument on the stack. Requires an `unsafe` block in case the stack is
			// empty for some reason.
			macro_rules! last {
				() => {{
					debug_assert_ne!(self.stack.len(), 0);
					*self.stack.last().unwrap_unchecked()
				}};
			}

			// Gets an argument from the argument stack
			macro_rules! arg {
				(&$idx:expr) => {{
					let idx = $idx;

					debug_assert!(idx < opcode.arity());
					// realistically shouldnt ever happen as args is also the values past the end too
					debug_assert!(idx <= args.len());

					args.get_unchecked(idx).assume_init_ref()
				}};

				($idx:expr) => {{
					let idx = $idx;

					debug_assert!(idx < opcode.arity());
					// realistically shouldnt ever happen as args is also the values past the end too
					debug_assert!(idx <= args.len());

					args.get_unchecked(idx).assume_init_read()
				}};
			}

			macro_rules! end {
				() => {
					args.get_unchecked_mut(0)
				};
			}

			macro_rules! push_no_resize {
				($value:expr) => {
					args.get_unchecked_mut(0).write($value);
					debug_assert_ne!(self.stack.len(), self.stack.capacity());
					self.stack.set_len(self.stack.len() + 1);
				};
			}

			match opcode {
				// Builtins

				// No need for a "target", as `self.program` is always GC'd.
				Opcode::PushConstant => {
					let constant = unsafe { self.program.constant_at(offset) };
					// dprint!("{constant:?}"); <-- no need for this, i dont think, as its not terribly useful to see
					self.stack.push(constant);
				}

				// SAFETY: program is well-defined, so jumps are always correct
				Opcode::Jump => unsafe {
					self.jump_to_relative(offset as isize);
				},
				Opcode::JumpIfTrue => {
					let arg = unsafe { arg![0] };
					// dprint!("JUMP_IF_TRUE: {arg:?}");

					if arg.to_boolean(self.env)? {
						// SAFETY: program is well-defined, so jumps are always correct
						unsafe { self.jump_to_relative(offset as isize) };
					}
				}
				Opcode::JumpIfFalse => {
					let arg = unsafe { arg![0] };
					// dprint!("JUMP_IF_FALSE: {arg:?}");

					if !arg.to_boolean(self.env)? {
						// SAFETY: program is well-defined, so jumps are always correct
						unsafe { self.jump_to_relative(offset as isize) }
					}
				}

				Opcode::GetVar => {
					let value = unsafe { self.get_variable(offset) }?;
					// dprint!("{} ({:?})", self.program.variable_name(offset), value);
					// gotta push, in case the stack isn't large enough
					self.stack.push(value);
				}

				Opcode::SetVar => {
					// SAFETY: construction of `Program`s guarantee that `SetVar` always has at least one
					// value on the stack (the value to assign)
					let value = unsafe { last!() };

					dprint!("= {} {:?}", self.program.variable_name(offset), value);

					// SAFETY: construction of `Program`s guarantees that `SetVar` will have an offset,
					// and that it's a a valid variable index.
					unsafe {
						self.set_variable(offset, value);
					}
				}

				#[cfg(feature = "extensions")]
				Opcode::SetDynamicVar => {
					let value = unsafe { arg![1] }; // read in case `.to_kstring` in the next line modifies args
					let name = unsafe { arg![0] }.to_knstring(self.env)?;
					let varname = VariableName::new(&name, self.env.opts())
						.map_err(|err| crate::Error::Todo(err.to_string()))?;

					dprint!("= {varname:?} {value:?}");

					// If it already exists, then just use that
					if let Some(index) = self.program.variable_index(&varname) {
						unsafe {
							self.set_variable(index, value);
						}
					} else {
						// check for compliance, even with the extension
						#[cfg(feature = "compliance")]
						if self.env.opts().compliance.variable_count
							&& self.dynamic_variables.len() + self.program.num_variables()
								> super::MAX_VARIABLE_COUNT
						{
							return Err(crate::Error::Todo(format!(
								"too many variables encountered (only {} allowed)",
								super::MAX_VARIABLE_COUNT
							)));
						}

						self.dynamic_variables.insert(varname.become_owned(), value);
					}

					// TODO: Can this be replaced with an `&mut MaybeUninit`?
					self.stack.push(value);
				}

				#[cfg(feature = "extensions")]
				Opcode::Interrupt => unsafe { self.handle_interrupt(Interrupt::from_usize_unchecked(offset))? },

				Opcode::SetVarPop => todo!(), //self.variables[offset] = unsafe{arg![0]}.clone(),

				// Arity 0
				Opcode::Prompt => {
					if let Some(prompted) = self.env.prompt()? {
						dprint!("PROMPT => {prompted:?}");
						unsafe { prompted.with_inner(|inner| self.stack.push(inner.into())) }
					} else {
						dprint!("PROMPT => {:?}", Value::NULL);
						self.stack.push(Value::NULL);
					}
				}
				Opcode::Random => {
					let rand = self.env.random()?.into();
					dprint!("RANDOM => {rand:?}");

					self.stack.push(rand)
				}

				Opcode::Dup => self.stack.push(unsafe { last!() }),

				// SAFETY: `function.rs` special-cases `DUMP` to ensure it has something, even tho
				// its arity is 0
				Opcode::Dump => {
					let last = unsafe { last!() };
					dprint!("DUMP {last:?}");
					last.kn_dump(self.env)?
				}

				// Arity 1
				#[cfg(feature = "stacktrace")]
				Opcode::Return => return Ok(unsafe { arg![0] }),

				#[cfg(not(feature = "stacktrace"))]
				Opcode::Return => {
					// There's somewhere to jump to, go there.
					if let Some(ip) = jumpstack.pop() {
						unsafe { self.jump_to(ip) };

						#[cfg(all(feature = "compliance", not(feature = "stacktrace")))]
						{
							self.callstack_len -= 1;
						}
					} else {
						std::hint::cold_path(); // Unlikely to have nowhere to jump

						// There's nowhere to jump to, return the block of code.
						debug_assert_eq!(self.stack.len(), 1, "should only have one value at the end");

						return Ok(self.stack.pop().unwrap_or_else(|| bug!("pop when nothing left")));
					}
				}

				Opcode::Call => {
					let arg = unsafe { arg![0] };

					// I wish there were gotos in rust sometimes...
					#[allow(clippy::never_loop)] // until this is cleaned up
					loop {
						#[cfg(feature = "stacktrace")]
						if let Some(name) =
							arg.as_block().and_then(|block| self.block_name_at(block.inner().0 as _))
						{
							dprint!("CALL {name}");
							let _ = name;
							break;
						}

						dprint!("CALL {arg:?}");
						break;
					}

					#[cfg(feature = "compliance")]
					if self.env.opts().compliance.check_callstack_size {
						let callstack_len = cfg_select! {
							feature = "stacktrace" => self.callstack.len(),
							_ => self.callstack_len
						};

						if callstack_len > crate::vm::MAX_CALLSTACK_DEPTH {
							return Err(crate::Error::StackOverflow);
						}
					}

					#[cfg(not(feature = "stacktrace"))]
					if let Some(block) = arg.as_block() {
						jumpstack.push(self.current_index);
						unsafe { self.jump_to(block.inner().0) };

						#[cfg(all(feature = "compliance", not(feature = "stacktrace")))]
						{
							self.callstack_len += 1;
						}
						continue;
					} else {
						std::hint::cold_path(); // Unlikely to `CALL` a non-block.
					}

					let value = arg.kn_call(self)?;
					self.stack.push(value); // TODO: can we use `push_no_resize`?
				}

				Opcode::Quit => {
					let status = unsafe { arg![0] }.to_integer(self.env)?;
					dprint!("QUIT {status:?}");
					self.env.quit(status)?;
				}

				Opcode::Output => {
					use std::io::Write;
					let value = unsafe { arg![0] };
					let kstring = value.to_knstring(self.env)?;
					let strref = kstring.as_str();

					dprint!("OUTPUT {strref:?}");

					#[cfg(feature = "older_knight_versions")]
					let version = self.env.opts().version;
					let mut output = self.env.output();

					if cfg_select! {
						feature = "older_knight_versions" => version == crate::options::Version::V4_0_0a,
						_ => false
					} {
						write!(output, "{strref}")
					} else {
						if let Some(stripped) = strref.strip_suffix('\\') {
							write!(output, "{stripped}")
						} else {
							writeln!(output, "{strref}")
						}
					}
					.map_err(|err| Error::IoError { func: "OUTPUT", err })?;
					let _ = output.flush(); // explicitly ignore errors with flushing

					// SAFETY: `Output` is guaranteed to be given an argument. We've also already
					// read from it.
					if cfg_select! {
						feature = "older_knight_versions" => version == crate::options::Version::V4_0_0a,
						_ => false
					} {
						unsafe {
							// todo: change the opcode when in newer knight version
							push_no_resize!(value);
						}
					} else {
						unsafe {
							push_no_resize!(Value::NULL);
						}
					}
				}

				Opcode::Length => {
					let arg = unsafe { arg![0] };
					dprint!("LENGTH {arg:?}");

					let length = Value::from(arg.kn_length(self.env)?);
					unsafe {
						push_no_resize!(length);
					}
				}
				Opcode::Not => unsafe {
					dprint!("! {:?}", arg![&0]);

					// TODO: should `kn_not` even exist?
					arg![0].kn_not(end!(), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Negate => unsafe {
					dprint!("~ {:?}", arg![&0]);
					arg![0].kn_negate(end!(), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Ascii => unsafe {
					dprint!("ASCII {:?}", arg![&0]);
					arg![0].kn_ascii(end!(), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Box => {
					dprint!(", {:?}", unsafe { arg![&0] });
					let boxed = List::boxed(unsafe { arg![0] }, self.env.gc());

					unsafe {
						boxed.with_inner(|inner| end!().write(inner.into()));
						self.stack.set_len(self.stack.len() + 1);
					}
				}
				Opcode::Head => unsafe {
					dprint!("[ {:?}", arg![&0]);
					arg![0].kn_head(end!(), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Tail => unsafe {
					dprint!("] {:?}", arg![&0]);
					arg![0].kn_tail(end!(), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Pop => continue, /* do nothing, the arity already popped */

				Opcode::Add => unsafe {
					let (start, rest) = args.split_at_mut_unchecked(1);
					let value = start.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let rhs = rest.get_unchecked(0).assume_init_read();
					dprint!("+ {value:?} {rhs:?}");

					value.kn_plus(rhs, start.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Sub => unsafe {
					let (start, rest) = args.split_at_mut_unchecked(1);
					let value = start.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let rhs = rest.get_unchecked(0).assume_init_read();
					dprint!("- {value:?} {rhs:?}");

					value.kn_minus(rhs, start.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Mul => unsafe {
					let (start, rest) = args.split_at_mut_unchecked(1);
					let value = start.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let rhs = rest.get_unchecked(0).assume_init_read();
					dprint!("* {value:?} {rhs:?}");

					value.kn_asterisk(rhs, start.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Div => unsafe {
					let (start, rest) = args.split_at_mut_unchecked(1);
					let value = start.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let rhs = rest.get_unchecked(0).assume_init_read();
					dprint!("/ {value:?} {rhs:?}");

					value.kn_slash(rhs, start.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Mod => unsafe {
					let (start, rest) = args.split_at_mut_unchecked(1);
					let value = start.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let rhs = rest.get_unchecked(0).assume_init_read();
					value.kn_percent(rhs, start.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Pow => unsafe {
					let (start, rest) = args.split_at_mut_unchecked(1);
					let value = start.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let rhs = rest.get_unchecked(0).assume_init_read();
					dprint!("^ {value:?} {rhs:?}");

					value.kn_caret(rhs, start.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},
				Opcode::Lth => {
					let value = unsafe { arg![0] };
					let rhs = unsafe { arg![1] };
					dprint!("< {value:?} {rhs:?}");

					let lth = (value.kn_compare(rhs, "<", self.env)? == Ordering::Less).into();
					unsafe {
						push_no_resize!(lth);
					}
				}
				Opcode::Gth => {
					let value = unsafe { arg![0] };
					let rhs = unsafe { arg![1] };
					dprint!("> {value:?} {rhs:?}");

					let gth = (value.kn_compare(rhs, ">", self.env)? == Ordering::Greater).into();
					unsafe {
						push_no_resize!(gth);
					}
				}

				Opcode::Eql => {
					let value = unsafe { arg![0] };
					let rhs = unsafe { arg![1] };
					dprint!("? {value:?} {rhs:?}");

					let eql = value.kn_equals(rhs, self.env)?.into();
					unsafe {
						push_no_resize!(eql);
					}
				}

				Opcode::Get => unsafe {
					let (first, rest) = args.split_at_mut_unchecked(1);
					let value = first.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let start = rest.get_unchecked(0).assume_init_read();
					let length = rest.get_unchecked(1).assume_init_read();
					dprint!("GET {value:?} {start:?} {length:?}");

					value.kn_get(start, length, first.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},

				Opcode::Set => unsafe {
					let (first, rest) = args.split_at_mut_unchecked(1);
					let value = first.get_unchecked(0).assume_init_read(); // read it so we can target it with `kn_plus`
					let start = rest.get_unchecked(0).assume_init_read();
					let length = rest.get_unchecked(1).assume_init_read();
					let repl = rest.get_unchecked(2).assume_init_read();
					dprint!("SET {value:?} {start:?} {length:?} {repl:?}");

					value.kn_set(start, length, repl, first.get_unchecked_mut(0), self.env)?;
					self.stack.set_len(self.stack.len() + 1);
				},

				// EXTENSIONS
				#[cfg(feature = "extensions")]
				Opcode::AssignDynamic => match offset {
					_ if offset == super::opcode::DynamicAssignment::Random as _ => {
						let target = unsafe { last!() };
						dprint!("= RANDOM {target:?}");
						let seed = target.to_integer(self.env)?;
						self.env.seed_random(seed);
					}
					_ => todo!("{:?}", offset),
				},
			}
		}
	}

	// SAFETY: offset must be a valid place to jump to
	#[allow(unused)] // temporarily
	unsafe fn jump_to(&mut self, offset: usize) {
		self.current_index = offset;
	}

	// SAFETY: offset must be a valid place to jump to
	unsafe fn jump_to_relative(&mut self, offset: isize) {
		let value = self.current_index.checked_add_signed(offset - 1);
		debug_assert!(value.is_some(), "offset out of bounds?");
		#[cfg(debug_assertions)]
		debug_assert!(value.unwrap() <= self.program.code_len(), "offset out of bounds?");

		// SAFETY: caller guarantees its a valid place to jump
		self.current_index = unsafe { value.unwrap_unchecked() };
	}

	// SAFETY: the `offset` must be a valid variable offset
	unsafe fn get_variable(&mut self, offset: usize) -> crate::Result<Value<'gc>> {
		debug_assert!(offset <= self.variables.len());

		let value = *unsafe { self.variables.get_unchecked(offset) };

		#[cfg(feature = "check-variables")]
		let value = if !self.env.opts().check_variables {
			value.unwrap_or_default()
		} else {
			value.ok_or_else(|| {
				crate::Error::UndefinedVariable(
					self.program.variable_name(offset).clone().become_owned(),
				)
			})?
		};

		Ok(value)
	}

	// SAFETY: the `offset` must be a valid variable offset
	unsafe fn set_variable(&mut self, offset: usize, value: Value<'gc>) {
		debug_assert!(offset <= self.variables.len());

		// TODO: rework how stacktraces work
		#[cfg(feature = "stacktrace")]
		if let Some(ref block) = value.as_block() {
			let varname = self.program.variable_name(offset);
			self.known_blocks.insert(block.inner().0, varname.clone());
		}

		#[cfg(feature = "check-variables")]
		let value = Some(value);

		*unsafe { self.variables.get_unchecked_mut(offset) } = value;
	}

	#[cfg(feature = "extensions")]
	#[inline(never)]
	fn run_eval<'gc2>(
		program: &crate::strings::KnStr,
		env: &mut Environment<'gc2>,
	) -> crate::Result<Value<'gc2>> {
		let parser =
			crate::parser::Parser::new(env, crate::span::ProgramSource::Eval, program.as_str())?;
		let program = parser.parse_program()?;
		Vm::new(&program, env).run_entire_program_without_argv()
	}

	#[cfg(feature = "extensions")]
	// SAFETY: The caller must ensure that the stack is properly setup for the interrupt that's being
	// passed.
	unsafe fn handle_interrupt(
		&mut self,
		interrupt: crate::vm::opcode::Interrupt,
	) -> crate::Result<()> {
		use crate::vm::opcode::Interrupt;

		match interrupt {
			// TODO: the `vm` evals in its entirely own vm, which isnt what we wnat
			Interrupt::Eval => {
				let arg = self.stack.pop().unwrap();
				// dprint!("EVAL {arg:?}");

				let program = arg.to_knstring(self.env)?;
				let value = Self::run_eval(&program, self.env)?;

				self.stack.push(value);
				Ok(())
			}

			Interrupt::System => {
				let arg = self.stack.pop().unwrap();
				// dprint!("` {arg:?}");

				let cmd = arg.to_knstring(self.env)?;
				let stdout = self.env.system(&cmd)?;

				// TODO: is this actually safe?
				unsafe {
					let output = Value::from(stdout.assume_used());
					self.stack.push(output);
				}
				Ok(())
			}

			Interrupt::Variable => {
				let arg = self.stack.pop().unwrap();
				// dprint!("VALUE {arg:?}");

				let variable_name = arg.to_knstring(self.env)?;

				let varname = VariableName::new(&variable_name, self.env.opts())
					.map_err(|err| crate::Error::Todo(err.to_string()))?;

				let value =
					if let Some(compiletime_variable_offset) = self.program.variable_index(&varname) {
						// SAFETY: `variable_index` ensures it always returns a valid index., i think
						unsafe { self.get_variable(compiletime_variable_offset)? }
					} else {
						*self
							.dynamic_variables
							.get(&varname)
							.ok_or_else(|| crate::Error::UndefinedVariable(varname.become_owned()))?
					};
				self.stack.push(value);

				Ok(())
			}

			Interrupt::Use => {
				let arg = self.stack.pop().unwrap();
				// dprint!("USE {arg:?}");

				let string = std::fs::read_to_string(arg.to_knstring(self.env)?.as_str())
					.map_err(|err| Error::IoError { func: "USE", err })?;

				let knstr = &crate::strings::KnStr::new(&string, self.env.opts())?;

				let result = Self::run_eval(knstr, self.env)?;

				self.stack.push(result);
				Ok(())
			}

			#[cfg(feature = "stacktrace")]
			Interrupt::Stacktrace => {
				let stacktrace = crate::value::KnString::new(
					self.stacktrace().to_string(),
					self.env.opts(),
					self.env.gc(),
				)?;

				// dprint!("XSTACKTRACE");

				unsafe {
					stacktrace.with_inner(|inner| self.stack.push(inner.into()));
				}

				Ok(())
			}

			Interrupt::Sort => {
				// SAFETY: caller guarantees that the stack has at least one element for this
				let arg = self.stack.pop().unwrap();
				// dprint!("XSORT {arg:?}");

				todo!("{:?}", arg)
			}
		}
	}
}
