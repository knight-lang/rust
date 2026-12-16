use crate::gc::slot::{GcSlot, GcSlotable};
use crate::gc::{
	Allocated, AsValueInner, AtomicFlags, Flags, GarbageCollected, Gc, GcRoot, Markable, ValueInner,
};
use crate::parser::{ParseError, Parseable, Parser};
use crate::strings::KnStr;
use crate::value::{Boolean, Integer, KnString, NamedType, ToBoolean, ToInteger, ToKnString};
use crate::{Environment, Options};
use std::cmp::Ordering;
use std::fmt::{self, Debug, Formatter};
use std::mem::{size_of, ManuallyDrop, MaybeUninit};
use std::slice::SliceIndex;

use super::{Value, ValueAlign, ALLOC_VALUE_SIZE_IN_BYTES};

#[repr(transparent)]
pub struct List<'gc>(*const Inner<'gc>);

#[cfg_attr(debug_assertions, allow(unused))]
pub(crate) mod consts {
	#[allow(clippy::wildcard_imports)]
	use super::*;

	pub const JUST_TRUE: List = List(&raw const JUST_TRUE_INNER);
	static JUST_TRUE_INNER: Inner = Inner {
		_alignment: ValueAlign,
		// TODO: make the `FLAG_CUSTOM_2` use a function.
		flags: AtomicFlags::new(
			Flags::GC_STATIC.union(ALLOCATED_FLAG).union(Flags::IS_LIST).union(Flags::CUSTOM_2),
		),
		_align: MaybeUninit::uninit(),
		kind: Kind { embedded: [Value::TRUE; MAX_EMBEDDED_LENGTH] },
	};
}

/// Represents the ability to be converted to a [`List`].
pub trait ToList<'gc> {
	/// Converts `self` to a [`List`].
	fn to_list(&self, env: &mut Environment<'gc>) -> crate::Result<GcRoot<'gc, List<'gc>>>;
}

sa::assert_eq_align!(crate::gc::ValueInner, Inner);
sa::assert_eq_size!(crate::gc::ValueInner, Inner);

// SAFETY: We never deallocate it without flags, and flags are atomicu8. TODO: actual gc
unsafe impl Send for Inner<'_> {}

// SAFETY: We never deallocate it without flags, and flags are atomicu8. TODO: actual gc
unsafe impl Sync for Inner<'_> {}

const ALLOCATED_FLAG: Flags = Flags::CUSTOM_0;
// const IS_CONCAT_FLAG: Flags = Flags::CUSTOM_1;
const SIZE_MASK_FLAG: Flags = Flags::CUSTOM_2.union(Flags::CUSTOM_3);
const SIZE_MASK_SHIFT: u8 = 6;
const MAX_EMBEDDED_LENGTH: usize = (SIZE_MASK_FLAG.bits() >> SIZE_MASK_SHIFT) as usize;

// TODO: If this isn't true, we're wasting space!
sa::const_assert_eq!(
	MAX_EMBEDDED_LENGTH,
	(ALLOC_VALUE_SIZE_IN_BYTES - size_of::<u8>()) / size_of::<Value>()
);

#[repr(C)]
struct Inner<'gc> {
	_alignment: ValueAlign,
	flags: AtomicFlags,
	_align: MaybeUninit<[u8; 7]>, // TODO: don't use a constant
	kind: Kind<'gc>,
}

#[repr(C)]
union Kind<'gc> {
	embedded: [Value<'gc>; MAX_EMBEDDED_LENGTH],
	alloc: Alloc<'gc>,
}

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Alloc<'gc> {
	ptr: *const Value<'gc>,
	len: usize,
}

sa::const_assert_eq!(size_of::<Inner<'_>>(), ALLOC_VALUE_SIZE_IN_BYTES);
sa::assert_eq_size!(List, super::Value);

impl Default for List<'_> {
	#[inline]
	fn default() -> Self {
		static EMPTY_INNER: Inner<'_> = Inner {
			_alignment: ValueAlign,
			flags: AtomicFlags::new(Flags::GC_STATIC.union(Flags::IS_LIST)),
			_align: MaybeUninit::uninit(),
			kind: Kind { embedded: [Value::NULL; MAX_EMBEDDED_LENGTH] },
		};
		Self(&raw const EMPTY_INNER)
	}
}

impl Eq for List<'_> {}
impl PartialEq for List<'_> {
	fn eq(&self, rhs: &Self) -> bool {
		if self.0 == rhs.0 {
			return true;
		}

		if self.len() != rhs.len() {
			return false;
		}

		self.iter().zip(rhs.iter()).all(|(left, right)| left == right)
	}
}

impl PartialEq<[Value<'_>]> for List<'_> {
	fn eq(&self, rhs: &[Value<'_>]) -> bool {
		self.iter().zip(rhs).all(|(left, right)| left == *right)
	}
}

// same as `std::iter::TrustedLen` but it's stable
pub unsafe trait TrustedLen: Iterator {}
unsafe impl<T> TrustedLen for std::slice::Iter<'_, T> {}
unsafe impl<T> TrustedLen for std::vec::IntoIter<T> {}
unsafe impl TrustedLen for Iter<'_, '_> {}
unsafe impl<A, B> TrustedLen for std::iter::Chain<A, B>
where
	A: TrustedLen,
	B: TrustedLen<Item = <A as Iterator>::Item>,
{
}

impl<'gc> List<'gc> {
	/// The maximum length a list can be when compliance checking is enabled.
	pub const COMPLIANCE_MAX_LEN: usize = i32::MAX as usize;

	#[must_use]
	pub fn into_raw(self) -> *const ValueInner {
		self.0.cast()
	}

	#[must_use]
	pub unsafe fn from_raw(ptr: *const ValueInner) -> Self {
		Self(ptr.cast())
	}

	pub fn boxed(value: Value<'gc>, gc: &'gc Gc) -> GcRoot<'gc, Self> {
		Self::from_slice_unvalidated(&[value], gc)
	}

	pub fn from_slice(
		source: &[Value<'gc>],
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'gc, Self>> {
		#[cfg(feature = "compliance")]
		if opts.compliance.check_container_length && Self::COMPLIANCE_MAX_LEN < source.len() {
			return Err(crate::Error::ListIsTooLarge);
		}

		#[cfg(not(feature = "compliance"))]
		let _ = opts;

		Ok(Self::from_slice_unvalidated(source, gc))
	}

	pub fn from_slice_unvalidated(source: &[Value<'gc>], gc: &'gc Gc) -> GcRoot<'gc, Self> {
		match source.len() {
			0 => GcRoot::new_unchecked(Self::default()),
			1..=MAX_EMBEDDED_LENGTH => unsafe { Self::new_embedded(source, gc) },
			_ => Self::new_alloc(source.to_vec(), gc),
		}
	}

	// pub fn from_slice_unvalidated2(source: &[Value<'gc>], gc: &'gc Gc) -> GcRoot<'gc, Self> {
	// 	if source.len() == 0{
	// 		return GcRoot::new_unchecked(Self::default());
	// 	}

	// 		1..=MAX_EMBEDDED_LENGTH => unsafe { Self::new_embedded(source, gc) },
	// 		_ => Self::new_alloc(source.to_vec(), gc),
	// 	}
	// }

	pub fn new<I>(source: I, opts: &Options, gc: &'gc Gc) -> crate::Result<GcRoot<'gc, Self>>
	where
		I: IntoIterator<Item = Value<'gc>>,
		I::IntoIter: ExactSizeIterator + TrustedLen,
	{
		let source = source.into_iter();

		#[cfg(feature = "compliance")]
		if opts.compliance.check_container_length && Self::COMPLIANCE_MAX_LEN < source.len() {
			return Err(crate::Error::ListIsTooLarge);
		}

		#[cfg(not(feature = "compliance"))]
		let _ = opts;

		Ok(Self::new_unvalidated(source, gc))
	}

	pub fn new_unvalidated<I>(source: I, gc: &'gc Gc) -> GcRoot<'gc, Self>
	where
		I: IntoIterator<Item = Value<'gc>>,
		I::IntoIter: ExactSizeIterator + TrustedLen,
	{
		let source = source.into_iter();

		// // `exact_size_is_empty` isn't stable
		// if source.len() == 0 {
		// 	return GcRoot::new_unchecked(Self::default());
		// }

		// debug_assert!(source.len() <= MAX_EMBEDDED_LENGTH);
		// let inner = Self::allocate((source.len() as u8) << SIZE_MASK_SHIFT, gc);

		// unsafe {
		// 	(&raw mut (*inner).kind.embedded)
		// 		.cast::<Value<'gc>>()
		// 		.copy_from_nonoverlapping(source.as_ptr(), source.len());
		// }

		// GcRoot::new(&Self(inner), gc)

		match source.len() {
			0 => GcRoot::new_unchecked(Self::default()),
			//TODO
			1..=MAX_EMBEDDED_LENGTH => unsafe { Self::new_embedded(&source.collect::<Vec<_>>(), gc) },
			_ => Self::new_alloc(source.collect(), gc),
		}
	}

	// SAFETY: caller has to ensure source is exactly the right length
	unsafe fn new_embedded(source: &[Value<'gc>], gc: &'gc Gc) -> GcRoot<'gc, Self> {
		let len = source.len();
		debug_assert!(len <= MAX_EMBEDDED_LENGTH);

		let builder =
			unsafe { gc.allocate::<Self>(Flags::new_custom((len as u8) << SIZE_MASK_SHIFT)) };
		let slot = builder.slot().cast::<Inner>();

		unsafe {
			(&raw mut (*slot).kind.embedded)
				.cast::<Value<'gc>>()
				.copy_from_nonoverlapping(source.as_ptr(), len);
		}

		unsafe { builder.finish() }
	}

	fn new_alloc(mut source: Vec<Value<'gc>>, gc: &'gc Gc) -> GcRoot<'gc, Self> {
		// debug_assert!(source.len() > MAX_EMBEDDED_LENGTH); TODO: remove me when `add` is updated to use an alloc variant

		let builder = unsafe { gc.allocate::<Self>(ALLOCATED_FLAG) };
		let slot = builder.slot().cast::<Inner>();

		source.shrink_to_fit();

		unsafe {
			(&raw mut (*slot).kind.alloc.len).write(source.len());
			(&raw mut (*slot).kind.alloc.ptr).write(ManuallyDrop::new(source).as_mut_ptr());
		}

		unsafe { builder.finish() }
	}

	fn flags_and_inner(&self) -> (Flags, *mut Inner<'gc>) {
		unsafe {
			// TODO: orderings
			((*self.0).flags.load(std::sync::atomic::Ordering::Relaxed), self.0 as _)
		}
	}

	#[must_use]
	pub fn iter(&self) -> Iter<'_, 'gc> {
		self.into_iter()
	}

	#[deprecated] // won't work with non-slice types, if we ever add optimizations for those in
	fn __as_slice<'e>(&'e self) -> &'e [Value<'gc>] {
		let (flags, inner) = self.flags_and_inner();

		unsafe {
			let slice_ptr = if flags.contains(ALLOCATED_FLAG) {
				(&raw const (*inner).kind.alloc.ptr).read()
			} else {
				(*inner).kind.embedded.as_ptr()
			};

			std::slice::from_raw_parts(slice_ptr, self.len())
		}
	}

	#[must_use]
	pub fn len(&self) -> usize {
		let (flags, inner) = self.flags_and_inner();

		if flags.contains(ALLOCATED_FLAG) {
			unsafe { (&raw const (*inner).kind.alloc.len).read() }
		} else {
			(flags.bits() as usize) >> SIZE_MASK_SHIFT
		}
	}

	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	pub fn join(
		&self,
		sep: &KnStr,
		env: &mut Environment<'gc>,
	) -> crate::Result<GcRoot<'gc, KnString<'gc>>> {
		let mut s = String::new();
		let mut first = true;

		for element in self {
			if first {
				first = false;
			} else {
				s.push_str(sep.as_str());
			}

			let ele_str = element.to_knstring(env)?;

			unsafe {
				ele_str.with_inner(|inner| s.push_str(inner.as_str()));
			}
		}
		Ok(KnString::new(s, env.opts(), env.gc())?)
		// // Ok(GcRoot::new_unchecked(Self(self.0, PhantomData)))
		// env.gc().pause();

		// let chars = self
		// 	.chars()
		// 	.map(|c| {
		// 		let chr_string = Self::new_unvalidated(c.to_string(), env.gc());
		// 		unsafe { chr_string.assume_used() }.into()
		// 	})
		// 	.collect::<Vec<_>>();

		// // COMPLIANCE: If `self` is within the container bounds, so is the length of its chars.
		// let result = List::new_unvalidated(chars, env.gc());
		// env.gc().unpause();

		// Ok(result)
	}

	pub fn concat(
		&self,
		other: &Self,
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'_, Self>> {
		// todo: use a "concat" variant
		Self::new(self.into_iter().chain(other).collect::<Vec<_>>(), opts, gc)
	}

	pub fn repeat(
		&self,
		amount: usize,
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'_, Self>> {
		if self.len().checked_mul(amount).is_none_or(|f| f > isize::MAX as usize) {
			return Err(crate::Error::Todo("bounds too large!".to_string()));
		}

		if amount == 0 || self.is_empty() {
			return Ok(GcRoot::new_unchecked(Self::default()));
		}

		if amount == 1 {
			return Ok(GcRoot::new_unchecked(Self(self.0)));
		}

		// todo: optimized variant?
		Self::new(self.__as_slice().repeat(amount), opts, gc)
	}

	pub fn head(&self, _gc: &'gc Gc) -> crate::Result<Value<'gc>> {
		self.into_iter().next().ok_or(crate::Error::DomainError("empty list for head"))
	}

	#[must_use]
	pub fn get(&self, index: usize) -> Option<Value<'gc>> {
		self.into_iter().nth(index)
	}

	pub fn tail(&self, gc: &'gc Gc) -> crate::Result<GcRoot<'gc, Self>> {
		let rest =
			self.__as_slice().get(1..).ok_or(crate::Error::DomainError("empty list for head"))?;
		Ok(Self::from_slice_unvalidated(rest, gc))
	}

	pub fn try_get<I>(&self, index: I, gc: &'gc Gc) -> crate::Result<GcRoot<'gc, Self>>
	where
		I: SliceIndex<[Value<'gc>], Output = [Value<'gc>]>,
	{
		let rest = self
			.__as_slice()
			.get(index)
			.ok_or(crate::Error::DomainError("invalid args for get for list"))?;
		Ok(Self::from_slice_unvalidated(rest, gc))
	}

	pub fn try_set(
		&self,
		start: usize,
		len: usize,
		repl: &Self,
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'gc, Self>> {
		// TODO: optimize this
		let mut v = Vec::new();
		v.extend(&mut self.into_iter().take(start));
		v.extend(repl);
		v.extend(&mut self.into_iter().skip(start + len));
		Self::new(v, opts, gc)
	}

	pub fn try_cmp(
		&self,
		other: &Self,
		function: &'static str,
		env: &mut Environment<'gc>,
	) -> crate::Result<Ordering> {
		#[cfg(feature = "compliance")]
		if env.opts().compliance.strict_list_comparison {
			fn find_invalid<'a>(
				function: &'static str,
				iter: impl IntoIterator<Item = Value<'a>>,
			) -> crate::Result<()> {
				iter
					.into_iter()
					.find_map(|ele| {
						if ele.is_null() || ele.as_block().is_some() {
							Some(Err(crate::Error::TypeError { type_name: ele.type_name(), function }))
						} else {
							None
						}
					})
					.unwrap_or(Ok(()))
			}

			find_invalid(function, self)?;
			find_invalid(function, other)?;
		}

		for (left, right) in self.into_iter().zip(other) {
			let cmp = left.kn_compare(right, function, env)?;
			if cmp != Ordering::Equal {
				return Ok(cmp);
			}
		}

		Ok(self.len().cmp(&other.len()))
	}

	pub fn for_each<F, R>(&self, mut func: F)
	where
		F: FnMut(Value<'gc>),
	{
		for ele in self {
			func(ele);
		}
	}
}

impl<'list, 'gc> IntoIterator for &'list List<'gc> {
	type Item = Value<'gc>;
	type IntoIter = Iter<'list, 'gc>;

	fn into_iter(self) -> Self::IntoIter {
		// note: since we have a reference to a `List`, we know that all the values are rooted.
		Iter(self.__as_slice().iter())
	}
}

pub struct Iter<'list, 'gc>(std::slice::Iter<'list, Value<'gc>>);

impl std::iter::ExactSizeIterator for Iter<'_, '_> {}
impl<'list, 'gc> Iterator for Iter<'list, 'gc> {
	type Item = Value<'gc>;

	fn next(&mut self) -> Option<Self::Item> {
		self.0.next().copied()
	}

	fn size_hint(&self) -> (usize, Option<usize>) {
		self.0.size_hint()
	}
}

impl Debug for List<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		f.debug_list().entries(self).finish()
	}
}

unsafe impl<'gc> GcSlotable<'gc> for List<'gc> {
	const TYPE_FLAGS: Flags = Flags::TYPE_0;

	unsafe fn from_raw(slot: *const GcSlot) -> Self {
		unsafe { Self::from_raw(slot.cast()) }
	}

	fn into_raw(self) -> *const GcSlot {
		self.0.cast()
	}
}

unsafe impl Markable for List<'_> {
	unsafe fn mark(&self) {
		for value in self {
			unsafe {
				value.mark();
			}
		}
	}
}

unsafe impl Allocated for List<'_> {
	unsafe fn deallocate(self) {
		let (flags, inner) = self.flags_and_inner();
		debug_assert!(!flags.contains(Flags::GC_STATIC), "<called deallocate on a static?>");

		// If the string isn't allocated, then just return early.
		if !flags.contains(ALLOCATED_FLAG) {
			return;
		}

		// Free the memory associated with the allocated pointer.

		unsafe {
			let ptr = (&raw mut (*inner).kind.alloc.ptr).read() as *mut Value<'_>;
			let len = (&raw mut (*inner).kind.alloc.len).read();

			drop(Vec::from_raw_parts(ptr, len, len));
		}
	}
}

unsafe impl GarbageCollected for List<'_> {
	unsafe fn mark(&self) {
		for value in self {
			unsafe {
				value.mark();
			}
		}
	}

	unsafe fn deallocate(self) {
		let (flags, inner) = self.flags_and_inner();
		debug_assert!(!flags.contains(Flags::GC_STATIC), "<called deallocate on a static?>");

		// If the string isn't allocated, then just return early.
		if !flags.contains(ALLOCATED_FLAG) {
			return;
		}

		// Free the memory associated with the allocated pointer.

		unsafe {
			let ptr = (&raw mut (*inner).kind.alloc.ptr).read() as *mut Value<'_>;
			let len = (&raw mut (*inner).kind.alloc.len).read();

			drop(Vec::from_raw_parts(ptr, len, len));
		}
	}
}

unsafe impl<'gc> AsValueInner for List<'gc> {
	fn as_value_inner(&self) -> *const ValueInner {
		self.0.cast()
	}

	unsafe fn from_value_inner(inner: *const ValueInner) -> Self {
		unsafe { Self::from_raw(inner) }
	}
}

impl NamedType for List<'_> {
	#[inline]
	fn type_name(&self) -> &'static str {
		"List"
	}
}

impl ToBoolean for List<'_> {
	/// Returns whether the list is nonempty.
	#[inline]
	fn to_boolean(&self, _: &mut Environment<'_>) -> crate::Result<Boolean> {
		Ok(!self.is_empty())
	}
}

impl ToInteger for List<'_> {
	/// Returns the length of the list.
	#[inline]
	fn to_integer(&self, env: &mut Environment<'_>) -> crate::Result<Integer> {
		// If we check for compliance, and the container length is not checked, then
		// it's possible that the length is larger than `i32::MAX`.
		#[cfg(feature = "compliance")]
		if !env.opts().compliance.check_container_length {
			return Integer::new(self.len() as _, env.opts()).map_err(From::from);
		}

		#[cfg(not(feature = "compliance"))]
		let _ = env;

		Ok(Integer::new_unvalidated(self.len() as _))
	}
}

impl<'gc> ToKnString<'gc> for List<'gc> {
	/// Joins the string with a newline
	#[inline]
	fn to_knstring(&self, env: &mut Environment<'gc>) -> crate::Result<GcRoot<'gc, KnString<'gc>>> {
		self.join(KnStr::new_unvalidated("\n"), env)
	}
}

impl<'gc> ToList<'gc> for List<'gc> {
	/// Returns a new `self.`
	#[inline]
	fn to_list(&self, _: &mut Environment<'gc>) -> crate::Result<GcRoot<'gc, List<'gc>>> {
		Ok(GcRoot::new_unchecked(Self(self.0)))
	}
}

impl<'gc, 'path> Parseable<'_, 'path, 'gc> for List<'gc> {
	type Output = GcRoot<'gc, Self>;

	fn parse(
		parser: &mut Parser<'_, '_, 'path, '_>,
	) -> Result<Option<Self::Output>, ParseError<'path>> {
		if parser.advance_if('@').is_none() {
			return Ok(None);
		}

		Ok(Some(GcRoot::new_unchecked(Self::default())))
	}
}
