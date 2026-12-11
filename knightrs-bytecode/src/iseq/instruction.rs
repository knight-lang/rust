use crate::vm::Opcode;
use std::fmt::{self, Debug, Formatter};
use std::num::NonZeroI64;

/// The internal representation of an [`Instruction`]
type Repr = i64;

/// Type that represents an [`Instruction`] offset.
///
/// Note that while the type is [`i64`], it actually is an "i48", and passing
/// anything larger to [`Instruction::new_with_offset`] will panic.
pub type Offset = i64;

/// An instruction is the basic unit of code an [`ISeq`](super::ISeq) handles.
///
/// It's both an [`Opcode`] (what to do), and an [`Offset`] (if the opcode needs one)
//
// Internally, this is `(opcode) | (offset << 8)`
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Instruction(NonZeroI64); // nonzero for `Option` optimization purposes; no opcode is zero

impl Debug for Instruction {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		let opcode = self.opcode();

		let mut tup = f.debug_tuple("Instruction");
		tup.field(&opcode);
		if opcode.takes_offset() {
			tup.field(&self.offset());
		}
		tup.finish()
	}
}

impl Instruction {
	/// Creates a new [`Instruction`] for the given opcode, which shouldn't take an offset.
	///
	/// # Panics
	/// Panics if `opcode` takes an offset.
	#[must_use]
	pub const fn new_without_offset(opcode: Opcode) -> Self {
		assert!(!opcode.takes_offset()); // fine to normal panic, since this isn't hot path.

		debug_assert!(opcode as u8 != 0); // todo: is there a way to statically ensure none are zero?

		// SAFETY: no opcode is `0`
		Self(unsafe { NonZeroI64::new_unchecked(opcode as u8 as Repr) })
	}

	/// Creates a new [`Instruction`] for the given opcode, which should take an offset.
	///
	/// # Panics
	/// Panics if `opcode` takes an offset, or if `offset` is too large.
	#[must_use]
	pub const fn new_with_offset(opcode: Opcode, offset: Offset) -> Self {
		assert!(opcode.takes_offset());
		assert!(offset as Repr == ((offset as Repr) << 8) >> 8, "offset too large");

		debug_assert!(opcode as u8 != 0); // todo: is there a way to statically ensure none are zero?

		// SAFETY: no opcode is `0`, so offset doesn't matter
		Self(unsafe { NonZeroI64::new_unchecked((offset as Repr) << 8 | (opcode as u8 as Repr)) })
	}

	/// Fetches the [`Opcode`]
	#[must_use]
	pub const fn opcode(self) -> Opcode {
		// SAFETY: bottom byte is the opcode by construction, and only valid opcodes are supplied.
		unsafe { Opcode::from_byte_unchecked(self.0.get() as u8) }
	}

	/// Fetches the [`Offset`].
	#[must_use]
	pub const fn offset(self) -> Offset {
		(self.0.get() >> 8) as Offset
	}
}
