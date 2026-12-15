use std::mem::{align_of, size_of, MaybeUninit};
use std::sync::atomic::{AtomicU8, Ordering};

use crate::gc::Markable;

/// An intentionally-empty type used to force alignments of enclosing structs to be
/// equivalent to [`GcSlot`].
#[repr(align(32))]
pub struct Alignment;

sa::const_assert_eq!(size_of::<Alignment>(), 0); // Alignment must be a ZST.
sa::const_assert!(align_of::<Alignment>() <= size_of::<GcSlot>()); // If it's larger, then we're wasting space

/// The total size of a [`GcSlot`].
pub(crate) const SLOT_SIZE: usize = 32;

/// A `GcSlot` represents a single slot within a [`GC`](super::GC).
///
/// All natively allocated Knight types ([`KnString`] and [`List`], but also [`Custom`] when custom
/// types are enabled) are specially designed so that they have the same alignment as this struct,
/// and also have their first field as `flags`, so that they can be seamlessly casted to and from
/// this type.
#[repr(C)]
pub(crate) struct GcSlot {
	/// Zero-sized alignment field, used to force all [`GcSlot`]s to have a predefined alignment.
	#[allow(unused)]
	_align: Alignment,

	/// The flags associated with this [`GcSlot`].
	///
	/// This is actually an [`Flag`] type, but since `Atomic<...>` isn't stable, it's `AtomicU8` now.
	///
	/// An all-zero `flags` indicates that the GC slot is unused; implementations must ensure that
	/// when manipulating `flags` they don't accidentally set it to 0.
	flags: AtomicU8,

	/// All the remaining data associated with the slot
	data: [MaybeUninit<u8>; SLOT_SIZE - size_of::<AtomicU8>()],
}

// Ensure size and alignment for `GcSlot` are valid
sa::const_assert_eq!(size_of::<GcSlot>(), SLOT_SIZE);
sa::assert_eq_align!(GcSlot, Alignment);

bitflags::bitflags! {
	pub(crate) struct Flags: u8 {
		/// Indicates a value has been marked active during a mark-and-sweep.
		const GC_MARKED = 1 << 0;

		/// Indicates a value is static, and shouldn't be a part of the GC cycle.
		const GC_STATIC = 1 << 1;

		/// The first flag that types can use in their [`GarbageCollected::TYPE_REPR`].
		const TYPE_0 = 1 << 2;

		/// The second flag that types can use in their [`GarbageCollected::TYPE_REPR`].
		const TYPE_1 = 1 << 2;

		/// The mask that's used to find the type flags.
		const TYPE_MASK = Self::TYPE_0.union(Self::TYPE_1).bits();

		/// Indicates the [`ValueInner`] contains a custom type.
		/// (Note: must check if [`IS_STRING`] isn't set, as it uses `CUSTOM_0_DONTUSE`)
		const IS_CUSTOM = 1 << 4;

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

/// A trait used to indicate something can be used as par tof a [`GcSlot`].
///
/// # Safety
/// Types must ensure that the `TYPE_REPR` is nonzero, uniquely identifies that type, and only
/// contains some union of [`Flags::TYPE_0`] and [`Flags::TYPE_1`].
///
/// "Uniquely identifies that type" means if `slot.flags & Flags::TYPE_MASK == TYPE_REPR`, then the
/// type of the underlying data in the  [`GcSlot`] must be `Self`, and no other type has the same
/// flag representation.
///
/// Additionally, implementations MUST ensure that `deallocate` does not call `deallocate` or
/// `mark` on any other [`GarbageCollected`] values---they can only deallocate their own memory.
pub(crate) unsafe trait GarbageCollected: Markable {
	/// A non-zero union of either [`Flags::TYPE_0`] and [`Flags::TYPE_1`] which uniquely identifies
	/// this type.
	const TYPE_REPR: Flags;

	/// Converts from the `slot` to an instance of `Self`.
	///
	/// # Safety
	/// Callers must ensure that the `slot` both (a) actually contains a `Self`, and (b) has all
	/// of the `data` in it actually initialized.
	unsafe fn from_raw<'gc>(slot: *const GcSlot) -> Self;

	/// Frees all the memory relating to `self`, **but not** memory relating to other
	/// [`GarbageCollected`] types, as those types will have their own `deallocate` called as needed.
	///
	/// # Safety
	/// It's fundamentally unsafe to call this function from anywhere other than within the [`GC`],
	/// as the GC is in charge of dictating which types need to be allocated.
	unsafe fn deallocate(self);
}

impl GcSlot {
	/// An unallocated [`GcSlot`].
	#[allow(clippy::declare_interior_mutable_const)] // It's meant to be copied as needed
	pub const EMPTY: GcSlot = GcSlot {
		_align: Alignment,
		flags: AtomicU8::new(0),
		data: [MaybeUninit::uninit(); SLOT_SIZE - size_of::<AtomicU8>()],
	};

	/// Fetches the flags for the `GcSlot`.
	fn flags(&self) -> Flags {
		Flags::from_bits(self.flags.load(Ordering::SeqCst)).unwrap()
	}

	/// Attempts to convert `self` to a `T`, returning `None` if the `self` doesn't contain a `T`.
	///
	/// # Safety
	/// The caller must ensure that the `data` of `self` is suitably initialized for a value of
	/// type `T`, if `self` indeed is a `T`.
	pub unsafe fn downcast<T: GarbageCollected>(&self) -> Option<T> {
		if (self.flags() & Flags::TYPE_MASK).contains(T::TYPE_REPR) {
			// SAFETY: `GarbageCollected` implementations ensure that `T::TYPE_REPR` uniquely picks out
			// `T`, and the caller guarantees that data has all been initialized.
			Some(unsafe { T::from_raw(self) })
		} else {
			None
		}
	}

	/// Marks `self`, and then calls the mark function of the underlying type.
	pub(super) unsafe fn mark(&self) {
		// Indicate the current slot as marked, and fetch its flags.
		let flags =
			Flags::from_bits(self.flags.fetch_or(Flags::GC_MARKED.bits(), Ordering::SeqCst)).unwrap();

		// If it was already marked, then don't loop again.
		if flags.contains(Flags::GC_MARKED) {
			dbg!("can we even loop?");
			return;
		}

		// if let

		todo!()
		// 	if let Some(list) = unsafe { Self::as_list(this) } {
		// 		unsafe {
		// 			list.mark();
		// 		}
		// 	}
	}

	// pub(crate) unsafe fn deallocate(this: *const Self, check: bool) {
	// 	debug_assert_eq!(unsafe { &*Self::flags(this) }.load(Ordering::SeqCst) & FLAG_GC_STATIC, 0);

	// 	if let Some(string) = unsafe { Self::as_knstring(this) } {
	// 		unsafe {
	// 			string.deallocate();
	// 		}
	// 	} else if let Some(list) = unsafe { Self::as_list(this) } {
	// 		unsafe {
	// 			list.deallocate();
	// 		}
	// 	} else if check {
	// 		unreachable!("non-list non-string encountered?");
	// 	}

	// 	// Mark it as `0` to indicate it's unused.
	// 	unsafe { &*Self::flags(this) }.store(0, Ordering::SeqCst);
	// }
}
