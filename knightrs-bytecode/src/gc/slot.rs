// TODO: this entire file uses `&self` references, which means we can't access things concurrently
// behind a mutable reference and a normal reference.
use std::marker::PhantomData;
use std::mem::{align_of, size_of, MaybeUninit};
use std::sync::atomic::Ordering;

use crate::gc::{Allocated, AtomicFlags, Flags, Gc, Markable};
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
	/// This is actually an [`Flag`] type, but since `Atomic<...>` isn't stable, it's `AtomicFlags` now.
	///
	/// An all-zero `flags` indicates that the GC slot is unused; implementations must ensure that
	/// when manipulating `flags` they don't accidentally set it to 0.
	flags: AtomicFlags,

	/// All the remaining data associated with the slot
	data: [MaybeUninit<u8>; Self::SLOT_SIZE - size_of::<AtomicFlags>()],
}

// Ensure size and alignment for `GcSlot` are valid
sa::const_assert_eq!(size_of::<GcSlot>(), GcSlot::SLOT_SIZE);
sa::assert_eq_align!(GcSlot, Alignment);

pub struct SlotBuilder<'gc, T> {
	slot: *mut GcSlot,
	gc: &'gc Gc,
	_phantom: PhantomData<(&'gc (), T)>,
}

impl<'gc, T: GcSlotable<'gc> + super::AsValueInner> SlotBuilder<'gc, T> {
	pub(super) unsafe fn new(gc: &'gc Gc, slot: *mut GcSlot, custom_flags: Flags) -> Self {
		debug_assert!(!custom_flags.contains(Flags::NON_CUSTOM_MASK));

		unsafe {
			GcSlot::set_flags(slot, T::TYPE_FLAGS | custom_flags | Flags::GC_INIT);
		}

		Self { gc, slot, _phantom: PhantomData }
	}

	/// Fetches the slot.
	pub fn slot(&self) -> *mut GcSlot {
		self.slot
	}

	pub unsafe fn finish(self) -> super::GcRoot<'gc, T> {
		// TODO: this fetch remove should be a part of GcRoot when its done
		let _ = unsafe { &*GcSlot::flags(self.slot) }.fetch_remove(Flags::GC_INIT, Ordering::SeqCst);
		super::GcRoot(unsafe { T::from_raw(self.slot) }, Some(self.gc))
	}
}

/// A trait used to indicate something can be used as par tof a [`GcSlot`].
///
/// # Safety
/// Types must ensure that the `TYPE_FLAGS` is nonzero, uniquely identifies that type, and only
/// contains some union of [`Flags::TYPE_0`] and [`Flags::TYPE_1`].
///
/// "Uniquely identifies that type" means if `slot.flags & Flags::TYPE_MASK == TYPE_FLAGS`, then the
/// type of the underlying data in the  [`GcSlot`] must be `Self`, and no other type has the same
/// flag representation.
///
/// Additionally, implementations MUST ensure that `deallocate` does not call `deallocate` or
/// `mark` on any other [`GcSlotable`] values---they can only deallocate their own memory.
pub(crate) unsafe trait GcSlotable<'gc>: Markable {
	/// A non-zero union of either [`Flags::TYPE_0`] and [`Flags::TYPE_1`] which uniquely identifies
	/// this type.
	const TYPE_FLAGS: Flags;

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
		flags: AtomicFlags::new(Flags::EMPTY),
		data: [MaybeUninit::uninit(); Self::SLOT_SIZE - size_of::<AtomicFlags>()],
	};

	/// Sets the flags to `flags`.
	///
	/// # Safety
	/// flags needs to be valid. or something? i need to figure out how safety with slots works.
	pub(super) unsafe fn set_flags(this: *const Self, flags: Flags) {
		unsafe { &*Self::flags(this) }.store(flags, Ordering::SeqCst);
	}

	fn flags(this: *const Self) -> *const AtomicFlags {
		unsafe { &raw const (*this).flags }
	}

	/// Fetches the flags for the `GcSlot`.
	fn flags_old(&self) -> Flags {
		self.flags.load(Ordering::SeqCst)
	}

	/// Returns whether this slot is currently being occupied or not.
	pub fn is_unoccupied(&self) -> bool {
		self.flags.load(Ordering::SeqCst) == Flags::EMPTY
	}

	/// Returns whether this slot has been marked
	pub fn is_marked(&self) -> bool {
		self.flags_old().contains(Flags::GC_MARKED)
	}

	/// Attempts to convert `self` to a `T`, returning `None` if the `self` doesn't contain a `T`.
	///
	/// # Safety
	/// The caller must ensure that the `data` of `self` is suitably initialized for a value of
	/// type `T`, if `self` indeed is a `T`.
	pub unsafe fn downcast<'x, T: GcSlotable<'x>>(&'x self) -> Option<T> {
		if (self.flags_old() & Flags::TYPE_MASK).contains(T::TYPE_FLAGS) {
			// SAFETY: `GcSlotable` implementations ensure that `T::TYPE_FLAGS` uniquely picks out
			// `T`, and the caller guarantees that data has all been initialized.
			Some(unsafe { T::from_raw(self) })
		} else {
			None
		}
	}

	/// Marks `self`, and then calls the mark function of the underlying type.
	pub(super) unsafe fn mark(&self) {
		// Indicate the current slot as marked, and fetch its flags.
		let flags = self.flags.fetch_insert(Flags::GC_MARKED, Ordering::SeqCst);

		// If it was already marked, then don't loop again.
		if flags.contains(Flags::GC_MARKED) {
			dbg!("can we even loop?");
			return;
		}

		todo!()
		// if let Some(list) = unsafe { self.downcast::<List>() } {
		// 	unsafe {
		// 		list.mark();
		// 	}
		// 	return;
		// }

		// #[cfg(feature = "custom-types")]
		// if let Some(custom) = unsafe { self.downcast::<Custom>() } {
		// 	unsafe {
		// 		custom.mark();
		// 	}
		// 	return;
		// }

		// // no marking for strings
		// debug_assert!(unsafe { self.downcast::<KnString>() }.is_some(), "what other type is there?");
	}

	pub(super) unsafe fn deallocate(&self) {
		// If it's static, then don't deallocate it.
		if self.flags.load(Ordering::SeqCst).contains(Flags::GC_STATIC) {
			return;
		}

		// if let Some(string) = unsafe { self.downcast::<KnString>() } {
		// 	unsafe {
		// 		string.deallocate();
		// 	}
		// } else if let Some(list) = unsafe { self.downcast::<List>() } {
		// 	unsafe {
		// 		list.deallocate();
		// 	}
		// } else {
		// 	if {
		// 		cfg_select! {
		// 			feature = "custom-types" => {
		// 				if let Some(custom) = unsafe { self.downcast::<Custom>() } {
		// 					unsafe {
		// 						custom.deallocate();
		// 					}
		// 					true
		// 				} else {
		// 					false
		// 				}
		// 			},
		// 			_ => false
		// 		}
		// 	} {
		// 		// do nothing
		// 	} else {
		// 		unreachable!("non-list non-string encountered todo: custom?")
		// 	}
		// }

		self.flags.store(Flags::EMPTY, Ordering::SeqCst);

		todo!()
	}
}
