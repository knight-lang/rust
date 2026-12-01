use crate::program::JumpIndex;

use super::NamedType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Block(JumpIndex);

impl NamedType for Block {
	fn type_name(&self) -> &'static str {
		"Block"
	}
}

impl Block {
	#[must_use]
	pub const fn new(idx: JumpIndex) -> Self {
		Self(idx)
	}

	#[must_use]
	pub fn inner(self) -> JumpIndex {
		self.0
	}
}
