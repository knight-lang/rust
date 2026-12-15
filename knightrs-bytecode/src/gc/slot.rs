use std::mem::{align_of, size_of, MaybeUninit};
use std::sync::atomic::{AtomicU8, Ordering};

use crate::gc::{Allocated, Markable};
use crate::value::{KnString, List};

/// An intentionally-empty type used to force alignments of enclosing structs to be
/// equivalent to [`GcSlot`].
#[repr(align(32))]
pub struct Alignment;

sa::const_assert_eq!(size_of::<Alignment>(), 0); // Alignment must be a ZST.
sa::const_assert!(align_of::<Alignment>() <= size_of::<GcSlot>()); // If it's larger, then we're wasting space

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
	data: [MaybeUninit<u8>; Self::SLOT_SIZE - size_of::<AtomicU8>()],
}

// Ensure size and alignment for `GcSlot` are valid
sa::const_assert_eq!(size_of::<GcSlot>(), GcSlot::SLOT_SIZE);
sa::assert_eq_align!(GcSlot, Alignment);

bitflags::bitflags! {
	pub(crate) struct Flags: u8 {
		/// Indicates a value has been marked active during a mark-and-sweep.
		const GC_MARKED = 1 << 0;

		/// Indicates a value is static, and shouldn't be a part of the GC cycle.
		const GC_STATIC = 1 << 1;

		/// The first flag that types can use in their [`GcSlotable::TYPE_REPR`].
		const TYPE_0 = 1 << 2;

		/// The second flag that types can use in their [`GcSlotable::TYPE_REPR`].
		const TYPE_1 = 1 << 3;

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
/// `mark` on any other [`GcSlotable`] values---they can only deallocate their own memory.
pub(crate) unsafe trait GcSlotable<'gc>: Markable {
	/// A non-zero union of either [`Flags::TYPE_0`] and [`Flags::TYPE_1`] which uniquely identifies
	/// this type.
	const TYPE_REPR: Flags;

	/// Converts from the `slot` to an instance of `Self`.
	///
	/// # Safety
	/// Callers must ensure that the `slot` both (a) actually contains a `Self`, and (b) has all
	/// of the `data` in it actually initialized.
	unsafe fn from_raw(slot: *const GcSlot) -> Self;

	/// Converts `self` to its underlying raw [`GcSlot`].
	fn into_raw(self) -> *const GcSlot;
}

impl GcSlot {
	/// The total size of a [`GcSlot`].
	pub(crate) const SLOT_SIZE: usize = 32;

	const UNUSED_FLAGS: u8 = 0;

	/// An unallocated [`GcSlot`].
	#[allow(clippy::declare_interior_mutable_const)] // It's meant to be copied as needed
	pub const EMPTY: GcSlot = GcSlot {
		_align: Alignment,
		flags: AtomicU8::new(0),
		data: [MaybeUninit::uninit(); Self::SLOT_SIZE - size_of::<AtomicU8>()],
	};

	/// Sets the flags to `flags`.
	///
	/// # Safety
	/// flags needs to be valid. or something? i need to figure out how safety with slots works.
	pub(super) unsafe fn set_flags(&self, flags: Flags) {
		self.flags.store(flags.bits(), Ordering::SeqCst);
	}

	/// Fetches the flags for the `GcSlot`.
	fn flags(&self) -> Flags {
		Flags::from_bits(self.flags.load(Ordering::SeqCst)).unwrap()
	}

	/// Returns whether this slot is currently being occupied or not.
	pub fn is_unoccupied(&self) -> bool {
		self.flags.load(Ordering::SeqCst) == Self::UNUSED_FLAGS
	}

	/// Returns whether this slot has been marked
	pub fn is_marked(&self) -> bool {
		self.flags().contains(Flags::GC_MARKED)
	}

	/// Attempts to convert `self` to a `T`, returning `None` if the `self` doesn't contain a `T`.
	///
	/// # Safety
	/// The caller must ensure that the `data` of `self` is suitably initialized for a value of
	/// type `T`, if `self` indeed is a `T`.
	pub unsafe fn downcast<T: GcSlotable>(&self) -> Option<T> {
		if (self.flags() & Flags::TYPE_MASK).contains(T::TYPE_REPR) {
			// SAFETY: `GcSlotable` implementations ensure that `T::TYPE_REPR` uniquely picks out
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

		if let Some(list) = unsafe { self.downcast::<List>() } {
			unsafe {
				list.mark();
			}
			return;
		}

		#[cfg(feature = "custom-types")]
		if let Some(custom) = unsafe { self.downcast::<Custom>() } {
			unsafe {
				custom.mark();
			}
			return;
		}

		// no marking for strings
		debug_assert!(unsafe { self.downcast::<KnString>() }.is_some(), "what other type is there?");
	}

	pub(super) unsafe fn deallocate(&self) {
		// If it's static, then don't deallocat eit.
		if self.flags().contains(Flags::GC_STATIC) {
			return;
		}

		if let Some(string) = unsafe { self.downcast::<KnString>() } {
			unsafe {
				string.deallocate();
			}
		} else if let Some(list) = unsafe { self.downcast::<List>() } {
			unsafe {
				list.deallocate();
			}
		} else {
			if {
				cfg_select! {
					feature = "custom-types" => {
						if let Some(custom) = unsafe { self.downcast::<Custom>() } {
							unsafe {
								custom.deallocate();
							}
							true
						} else {
							false
						}
					},
					_ => false
				}
			} {
				// do nothing
			} else {
				unreachable!("non-list non-string encountered todo: custom?")
			}
		}

		self.flags.store(Self::UNUSED_FLAGS, Ordering::SeqCst)
	}
}
