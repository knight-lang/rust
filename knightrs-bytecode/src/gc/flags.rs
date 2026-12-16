use std::sync::atomic::{AtomicU8, Ordering};

/// An Atomic version of the [`Flags`] struct.
#[derive(Debug, Default)]
#[repr(transparent)]
pub struct AtomicFlags(AtomicU8);

sa::assert_impl_all!(AtomicFlags: Send, Sync);
sa::assert_eq_align!(AtomicFlags, AtomicU8);
sa::assert_eq_size!(AtomicFlags, AtomicU8);

bitflags::bitflags! {
	#[derive(PartialEq, Eq)]
	pub struct Flags: u8 {
		/// Indicates a value has been marked active during a mark-and-sweep.
		const GC_MARKED = 1 << 0;

		/// Indicates a value is static, and shouldn't be a part of the GC cycle.
		const GC_STATIC = 1 << 1;

		/// A combination of flags that indicates a [`GcSlot`] is currently being constructed.
		///
		/// Once the GcSlot is done being initialized, this flag is cleared.
		// ^^^ TODO: HOW DO WE ACUTALLY IMPLEMENT THIS
		const GC_INIT = Self::GC_MARKED.union(Self::GC_STATIC).bits();

		/// The first flag that types can use in their [`GcSlotable::TYPE_REPR`].
		const TYPE_0 = 1 << 2;

		/// The second flag that types can use in their [`GcSlotable::TYPE_REPR`].
		const TYPE_1 = 1 << 3;

		const IS_STRING = 1<<2; // deprecated
		const IS_LIST = 1<<2; // deprecated

		/// The mask that's used to find the type flags.
		const TYPE_MASK = Self::TYPE_0.union(Self::TYPE_1).bits();

		/// A mask for every type that's not custom
		const NON_CUSTOM_MASK = Self::GC_MARKED.union(Self::GC_STATIC).union(Self::TYPE_MASK).bits();

		/// An unused flag that types can use for their own purposes.
		const CUSTOM_0 = 1 << 4;

		/// An unused flag that types can use for their own purposes.
		const CUSTOM_1 = 1 << 5;

		/// An unused flag that types can use for their own purposes.
		const CUSTOM_2 = 1 << 6;

		/// An unused flag that types can use for their own purposes.
		const CUSTOM_3 = 1 << 7;
	}
}

impl Flags {
	pub const EMPTY: Self = Self::new(0);

	pub const fn new(bits: u8) -> Self {
		Self::from_bits(bits).expect("All bits are")
	}

	pub const fn new_custom(bits: u8) -> Self {
		debug_assert!(bits & Self::NON_CUSTOM_MASK.bits() == 0);

		Self::new(bits)
	}
}

impl AtomicFlags {
	pub const fn new(flags: Flags) -> Self {
		Self(AtomicU8::new(flags.bits()))
	}

	pub fn load(&self, ordering: Ordering) -> Flags {
		Flags::new(self.0.load(ordering))
	}

	pub fn store(&self, value: Flags, ordering: Ordering) {
		self.0.store(value.bits(), ordering);
	}

	pub fn fetch_insert(&self, other: Flags, ordering: Ordering) -> Flags {
		Flags::new(self.0.fetch_or(other.bits(), ordering))
	}

	pub fn fetch_remove(&self, other: Flags, ordering: Ordering) -> Flags {
		Flags::new(self.0.fetch_and(!other.bits(), ordering))
	}
}
