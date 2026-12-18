use crate::value::ValueAlign;
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::fmt::{self, Debug, Formatter};
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

mod flags;
pub(crate) use flags::{AtomicFlags, Flags};

#[allow(unused)]
pub(crate) mod slot;
#[allow(unused)]
pub(crate) use slot::GcSlot;

/// Gc is the garbage collector for Knight [`Value`]s.
///
/// Layouts of allocated [`Value`]s are optimized to ensure that they all fit within
/// [`ALLOC_VALUE_SIZE`] bytes, which means they can easily be mass-allocated.
///
/// All allocated values are allocated via [`Gc::alloc_value_inner`].
#[must_use = "dropping `Gc` will leak all its memory"]
pub struct Gc {
	paused: AtomicBool,
	marking: AtomicBool,
	inner: RefCell<Inner>,
}

impl Debug for Gc {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		f.debug_struct("Gc").finish()
	}
}

struct Inner {
	// All allocated entries
	slots: Vec<*mut ValueInner>,

	// The next entry to return
	current_slot_index: usize,

	// "Root" entries
	roots: HashSet<*const ValueInner>,

	// additional makr funcitons
	mark_fns: HashMap<usize, Box<dyn Fn()>>,
}

pub const ALLOC_VALUE_SIZE: usize = 32;

#[repr(C)]
pub struct ValueInner {
	_align: ValueAlign,
	// Note if `flags` is zero that means the field is unused. This won't happen when it's used
	// because the `IS_XXX` bits will be set, at a minimum.
	flags: AtomicFlags,
	// TODO: make this data maybeuninit
	data: [MaybeUninit<u8>; ALLOC_VALUE_SIZE - std::mem::size_of::<AtomicU8>()],
}

#[allow(clippy::declare_interior_mutable_const)] // It's meant to be copied as needed
const EMPTY_INNER: ValueInner = ValueInner {
	_align: ValueAlign,
	flags: AtomicFlags::new(Flags::EMPTY),
	data: [MaybeUninit::uninit(); ALLOC_VALUE_SIZE - std::mem::size_of::<AtomicU8>()],
};

/// The options to give to [`Gc::new`]. More coming!
#[derive(Debug)]
#[non_exhaustive]
pub struct GcOptions {
	pub starting_cap: usize, // TODO
}

impl Default for GcOptions {
	fn default() -> Self {
		Self { starting_cap: 1000 }
	}
}

impl Default for Gc {
	fn default() -> Self {
		Self::new(&GcOptions::default())
	}
}

impl Gc {
	/// Constructs a new [`Gc`] with the given `opts`, and returns it.
	pub fn new(opts: &GcOptions) -> Self {
		Self {
			paused: AtomicBool::new(false),
			marking: AtomicBool::new(false),
			inner: Inner {
				slots: (0..opts.starting_cap).map(|_| Box::into_raw(Box::new(EMPTY_INNER))).collect(),
				roots: HashSet::new(),
				current_slot_index: 0,
				mark_fns: HashMap::new(),
			}
			.into(),
		}
	}

	/// Executes a function, calling [`Gc::shutdown`] afterwards.
	///
	/// As this function consumes `self` directly, and only passes a reference to the `func`, it is
	/// safe to call (as rust statically ensures no `'gc` references will outlive it.)
	pub fn execute<T>(self, func: impl FnOnce(&Self) -> T) -> T {
		let result = func(&self);

		// SAFETY: This function consumes `self` directly, and only passes a reference to `func`,
		// so there's no way that any live references to `self` will still exist.
		unsafe {
			self.shutdown();
		}

		result
	}

	/// Pauses the GC, for the duration of the `func`, so it won't be run.
	///
	/// This is used to protect critical parts of code where new entries are being added to the GC,
	/// to prevent it from running and clobbering them.
	pub fn pause_for<T>(&self, func: impl FnOnce() -> T) -> T {
		let old = self.paused.swap(true, Ordering::SeqCst);

		let result = func();

		let was_paused_during_func = self.paused.swap(old, Ordering::SeqCst);
		debug_assert!(was_paused_during_func); // or something got screwed up.

		result
	}

	// TODO: is there a way to not need this
	#[doc(hidden)]
	pub fn _pause(&self) {
		self.paused.store(true, Ordering::SeqCst);
	}

	#[doc(hidden)]
	pub fn _unpause(&self) {
		self.paused.store(false, Ordering::SeqCst);
	}

	// pub fn del_mark_fn(&self, index: usize) {
	// 	let _ = self.inner.borrow_mut().mark_fns.remove(&index).expect("mark fn already removed");
	// }

	// pub fn add_mark_fn(&self, func: Box<dyn Fn()>) -> usize {
	// 	let mut inner = self.inner.borrow_mut();
	// 	let len = inner.mark_fns.len();
	// 	inner.mark_fns.insert(len, func);
	// 	len
	// }

	/// Shuts down the [`Gc`] by cleaning up all memory associated with it.
	///
	/// # Safety <-- todo does this need to be safety?
	/// Callers must ensure that no references to anything the [`Gc`] has created will be used after
	/// calling this function.
	unsafe fn shutdown(self) {
		debug_assert!(!self.marking.load(Ordering::SeqCst)); // todo: which ordering?

		// TODO: this borrow isnt sound
		for &inner in &self.inner.borrow().slots {
			unsafe {
				ValueInner::deallocate(inner, false);
				drop(Box::from_raw(inner));
			}
		}
	}

	// Scans through the current GC entries, finding the next unoccupied one, if one exists.
	fn scan_for_open_inner(&self) -> Option<*mut ValueInner> {
		let mut inner = self.inner.borrow_mut();
		while inner.current_slot_index < inner.slots.len() {
			let value_inner = inner.slots[inner.current_slot_index];
			inner.current_slot_index += 1;
			if unsafe { &*ValueInner::flags(value_inner) }.load(Ordering::SeqCst) == Flags::EMPTY {
				return Some(value_inner);
			}
		}
		None
	}

	// Gets an unoccupied `ValueInner`, if one exists.
	fn next_open_inner(&self) -> *mut ValueInner {
		// If we can find one, then use that.
		if let Some(inner) = self.scan_for_open_inner() {
			return inner;
		}

		// Let's try to do a GC if we can, and see if we find one now.
		if !self.paused.load(Ordering::SeqCst) {
			unsafe {
				self.mark_and_sweep();
			}
			self.inner.borrow_mut().current_slot_index = 0;
			if let Some(inner) = self.scan_for_open_inner() {
				return inner;
			}
		}

		// nothing matched, even after doing a GC run. Let's increase the capacity, and try once again.
		let len = self.inner.borrow().slots.len();
		self.inner.borrow_mut().slots.extend((0..=len).map(|_| Box::into_raw(Box::new(EMPTY_INNER))));

		self.scan_for_open_inner().expect("we just extended")
	}

	/// Allocate another [`GcSlot`], possibly triggering a GC cycle if needed.
	///
	/// `custom_flags` must contain a union of any number (or zero) of the "custom" flags on
	/// the [`Flags`] type: [`Flags::CUSTOM_0`], [`Flags::CUSTOM_1`] , [`Flags::CUSTOM_2`],
	/// and [`Flags::CUSTOM_3`].
	///
	/// # Safety
	/// Callers must ensure that `custom_flags` is either zero, or only contains "custom flags"---
	/// it may not include any other [`Flags`] entries.
	#[allow(unused)]
	pub(crate) unsafe fn allocate<'gc, T: slot::GcSlotable<'gc> + AsValueInner>(
		&'gc self,
		custom_flags: Flags,
	) -> slot::SlotBuilder<'gc, T> {
		unsafe { slot::SlotBuilder::new(self, self.next_open_inner().cast(), custom_flags) }
	}

	/// Allocate another [`ValueInner`], possibly triggering a GC cycle if needed.
	///
	/// `flags` should contain the flags for the [`ValueInner`], and must:
	/// - Not contain [`FLAG_GC_MARKED`]
	/// - Contain [`FLAG_IS_CUSTOM`] or contain exactly one of [`FLAG_IS_STRING`] or [`FLAG_IS_LIST`].
	///
	/// # Safety
	/// Callers must ensure the above conditions are satisfied.
	pub unsafe fn alloc_value_inner(&self, flags: Flags) -> *mut ValueInner {
		debug_assert!(!flags.contains(Flags::GC_MARKED), "cannot already be marked");

		#[cfg(debug_assertions)]
		{
			// let ty = flags.contains(Flags::IS_STRING | Flags::IS_LIST | Flags::IS_CUSTOM);
			// // If we have all of them set, or
			// if ty == Flags::IS_STRING || ty == (Flags::IS_STRING | Flags::IS_CUSTOM) {
			// 	// that works
			// } else if ty == Flags::IS_LIST || ty == (Flags::IS_LIST | Flags::IS_CUSTOM) {
			// 	// also that works
			// } else if ty == Flags::IS_CUSTOM {
			// 	// that also works
			// } else {
			// 	unreachable!("type passed in wasn't correct: {flags:08b}");
			// }
		}

		// #[cfg(debug_assertions)]
		// if !self.inner.borrow().paused {
		// 	unsafe {
		// 		self.mark_and_sweep();
		// 	}
		// }

		let inner = self.next_open_inner();

		unsafe {
			(&raw mut (*inner).flags).write(AtomicFlags::new(flags));
		}

		inner
	}

	// /// Indicates that `root` is a "root node."
	// ///
	// /// This adds `root` to a list of nodes that'll assume to always be "live," so them and all their
	// /// children will be checked when marking-and-sweeping.
	// pub fn add_root(&self, root: Value) {
	// 	if root.__is_alloc() {
	// 		self.inner.borrow_mut().roots.insert(unsafe { root.__as_alloc() });
	// 	}
	// }

	// pub only for testing
	pub unsafe fn mark_and_sweep(&self) {
		// if we're currently marking, do not mark.
		if self.marking.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
			return;
		}

		for mark_fn in self.inner.borrow().mark_fns.values() {
			mark_fn();
		}

		// Mark all elements accessible from the root
		for &root in &self.inner.borrow().roots {
			unsafe {
				ValueInner::mark(root);
			}
		}

		// Sweep everything that's not needed
		for &inner in &self.inner.borrow().slots {
			let old =
				unsafe { &*ValueInner::flags(inner) }.fetch_remove(Flags::GC_MARKED, Ordering::SeqCst);

			debug_assert!(!old.contains(Flags::GC_STATIC), "attempted to sweep a static flag?");

			// If it wasn't previously marked, then free it.
			if old.contains(Flags::GC_MARKED) {
				unsafe {
					ValueInner::deallocate(inner, false);
				}
			}
		}

		self.marking.store(false, Ordering::SeqCst);
	}
}

/// A trait implemented by types that can be garbage collected.
///
/// # Safety
/// Implementors must ensure that all [`Markable`] types reachable from `self` are `mark`ed
/// themselves. If this is violated, double frees can occur.
pub unsafe trait Markable {
	/// Mark all the values reachable from `self` as "active".
	///
	/// Note that this will be called after `self` itself has been marked, so only children reachable
	/// from `self` need to be marked.
	///
	/// # Safety
	/// This may only be called during the `mark`ing of types themselves---calling this when the
	/// [`GC`] is not actively marking things is undefined.
	unsafe fn mark(&self);
}

/// A Trait implemented by types that are able to be garbage collected.
///
/// # Safety
/// ...
pub unsafe trait Allocated: Markable {
	/// Frees all the memory relating to `self`, **but not** memory relating to other
	/// [`GcSlotable`] types, as those types will have their own `deallocate` called as needed.
	///
	/// # Safety
	/// It's fundamentally unsafe to call this function from anywhere other than within the [`GC`],
	/// as the GC is in charge of dictating which types need to be allocated.
	unsafe fn deallocate(self);
}

/// A Trait implemented by types that are able to be garbage collected.
///
/// # Safety
/// Implementors must ensure that all of the methods are implemented correctly. More specifically,
/// they must ensure that:
///
/// - `mark`: _all_ [`GarbageCollected`] types reachable from `self` must be `mark`ed themselves.
//            If this is violated, then they might be freed before `self` is done with them.
pub unsafe trait GarbageCollected {
	/// Marks all the values reachable from `self` as "active."
	///
	/// Note that this is called after `self` has been marked itself, so only children reachable from
	/// `self` need to be marked.
	///
	/// # Safety
	/// This must only be called within a [`GarbageCollected::mark`] implementation. Calling it
	/// randomly will cause random things to be marked, which possibily will leak memory. (Which
	/// technically isn't undefined behaviour, but i've still marked it unsafe.)
	unsafe fn mark(&self);

	/// Frees all the memory related to `self`, **but not** memory related to [`GarbageCollected`]
	/// types `self` can access. (This is because they'll eventually have _thier_ `deallocate` called
	/// themselves.)
	///
	/// # Safety
	/// This shouldn't be called by anyone other than `GC.mark_and_sweep`, as there's no other way
	/// to ensure that nothing's used.
	unsafe fn deallocate(self);
}

impl ValueInner {
	/// Gets the flags
	fn flags(this: *const Self) -> *const AtomicFlags {
		unsafe { &raw const (*this).flags }
	}

	pub(crate) unsafe fn as_knstring<'gc>(this: *const Self) -> Option<crate::value::KnString<'gc>> {
		if unsafe { &*Self::flags(this) }.load(Ordering::SeqCst).contains(Flags::IS_STRING) {
			Some(unsafe { crate::value::KnString::from_raw(this) })
		} else {
			None
		}
	}

	pub(crate) unsafe fn as_list<'gc>(this: *const Self) -> Option<crate::value::List<'gc>> {
		if unsafe { &*Self::flags(this) }.load(Ordering::SeqCst).contains(Flags::IS_LIST) {
			Some(unsafe { crate::value::List::from_raw(this) })
		} else {
			None
		}
	}

	pub(crate) unsafe fn mark(this: *const Self) {
		let flags = unsafe { &*Self::flags(this) }.fetch_insert(Flags::GC_MARKED, Ordering::SeqCst);

		// Don't mark static things
		if flags.contains(Flags::GC_STATIC) {
			return;
		}

		// If it was already marked, it's a loop, don't go again
		if flags.contains(Flags::GC_MARKED) {
			dbg!("can we even loop?");
			return;
		}

		if let Some(list) = unsafe { Self::as_list(this) } {
			unsafe {
				list.mark();
			}
		}
	}

	pub(crate) unsafe fn deallocate(this: *const Self, check: bool) {
		debug_assert!(!unsafe { &*Self::flags(this) }
			.load(Ordering::SeqCst)
			.contains(Flags::GC_STATIC));

		if let Some(string) = unsafe { Self::as_knstring(this) } {
			unsafe {
				GarbageCollected::deallocate(string);
			}
		} else if let Some(list) = unsafe { Self::as_list(this) } {
			unsafe {
				list.deallocate();
			}
		} else if check {
			unreachable!("non-list non-string encountered?");
		}

		// Mark it as `0` to indicate it's unused.
		unsafe { &*Self::flags(this) }.store(Flags::EMPTY, Ordering::SeqCst);
	}
}

pub unsafe trait AsValueInner {
	fn as_value_inner(&self) -> *const ValueInner;
	unsafe fn from_value_inner(inner: *const ValueInner) -> Self;
}

pub struct GcRoot<'gc, T: AsValueInner>(T, Option<&'gc Gc>);

impl<T: AsValueInner + Debug> Debug for GcRoot<'_, T> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Debug::fmt(&self.0, f)
	}
}

impl<'gc, T: AsValueInner> GcRoot<'gc, T> {
	// safety: that from_value_inner seems like it could be unsafe potentially lol
	pub fn new(t: &T, gc: &'gc Gc) -> Self {
		let inner = t.as_value_inner();
		gc.inner.borrow_mut().roots.insert(inner);

		Self(unsafe { T::from_value_inner(inner) }, Some(gc))
	}

	// safetY: that from_value_inner seems like it could be unsafe potentially lol
	pub fn new_unchecked(t: T) -> Self {
		Self(t, None)
	}

	/// Gets the internal value
	pub fn as_ref(&self) -> &T {
		&self.0
	}

	// SAFETY: caller must ensure that it wno't be GC'd until it's a part of the root node list
	pub unsafe fn assume_used(&self) -> T {
		unsafe { T::from_value_inner(self.0.as_value_inner()) }
	}

	// SAFETY: The return value needs to now reference `self`
	pub unsafe fn with_inner<R>(mut self, func: impl FnOnce(T) -> R) -> R {
		let inner = unsafe { std::ptr::read(&raw const self.0) };
		let result = func(inner);

		self.unroot_inner();
		std::mem::forget(self);
		result
	}

	// Marks the value as a permanent gc root, and returns it.
	pub fn make_permanent(self) -> T {
		let inner = unsafe { std::ptr::read(&raw const self.0) };
		std::mem::forget(self);
		inner
	}

	fn unroot_inner(&mut self) {
		if let Some(gc) = self.1 {
			let mut gc_inner = gc.inner.borrow_mut();
			let inner = self.0.as_value_inner();

			if !gc_inner.roots.remove(&inner) {
				unreachable!("unroot of a non-rooted inner? inner={inner:?}, gc={:?}", &gc_inner.roots);
			}
		}
	}

	// pub unsafe fn unroot(mut self) {
	// 	unsafe {
	// 		self.unroot_inner();
	// 	}
	// 	let x = unsafe { std::ptr::read(&self.0) };
	// 	std::mem::forget(self);
	// 	x
	// }
}

impl<T: AsValueInner> Drop for GcRoot<'_, T> {
	fn drop(&mut self) {
		self.unroot_inner();
	}
}

impl<T: AsValueInner> std::ops::Deref for GcRoot<'_, T> {
	type Target = T;

	fn deref(&self) -> &Self::Target {
		&self.0
	}
}
