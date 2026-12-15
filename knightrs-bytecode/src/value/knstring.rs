use crate::gc::slot::{GcSlot, GcSlotable};
use crate::gc::{
	Allocated, AsValueInner, AtomicFlags, Flags, GarbageCollected, Gc, GcRoot, Markable, ValueInner,
};
use crate::parser::{ParseError, ParseErrorKind, Parseable, Parser};
use crate::value::{Boolean, Integer, List, NamedType, ToBoolean, ToInteger, ToList};
use crate::{Environment, Options};
use std::fmt::{self, Debug, Display, Formatter};
use std::marker::PhantomData;
use std::mem::{align_of, size_of, ManuallyDrop, MaybeUninit};
use std::slice::SliceIndex;
use std::sync::atomic::Ordering;

use super::{ValueAlign, ALLOC_VALUE_SIZE_IN_BYTES};
use crate::strings::{KnStr, StringError};

/// A KnString represents an allocated string within Knight, and is garbage collected.
///
/// (It's `Kn` because `String` is already a type in Rust, and I didn't want confusion.)
#[repr(transparent)]
pub struct KnString<'gc>(*const Inner, PhantomData<&'gc ()>);

/// Represents the ability to be converted to a [`KnString`].
pub trait ToKnString<'gc> {
	/// Converts `self` to a [`KnString`].
	fn to_knstring(&self, env: &mut Environment<'gc>) -> crate::Result<GcRoot<'gc, KnString<'gc>>>;
}

pub(crate) mod consts {

	#[allow(clippy::wildcard_imports)]
	use super::*;

	macro_rules! static_str {
		($id:literal) => {{
			static __INNER: Inner = static_inner($id);
			KnString(&__INNER, PhantomData)
		}};
	}

	const fn static_inner(string: &'static str) -> Inner {
		Inner {
			_alignment: ValueAlign,
			// TODO: make the `FLAG_CUSTOM_2` use a function.
			flags: AtomicFlags::new(Flags::GC_STATIC.union(Flags::IS_LIST).union(ALLOCATED_FLAG)),
			kind: Kind {
				alloc: Alloc {
					_padding: MaybeUninit::uninit(),
					ptr: string.as_ptr(),
					len: string.len(),
				},
			},
		}
	}

	// pub const EMPTY: KnString<'_> = static_str!("0");
	pub const TRUE: KnString<'_> = static_str!("true");
	pub const FALSE: KnString<'_> = static_str!("false");

	pub const LITERAL_MAX_LENGTH: usize = 20;
	pub(crate) unsafe fn lookup_literal(offset: usize) -> KnString<'static> {
		#[rustfmt::skip]
		static INNERS: [MaybeUninit<Inner>; LITERAL_MAX_LENGTH] = [
			MaybeUninit::new(static_inner("")),      // 0000 ... 0000 000 -- Null
			MaybeUninit::new(static_inner("0")),     // 0000 ... 0000 001 -- 0
			MaybeUninit::new(static_inner("false")), // 0000 ... 0000 010 -- false
			MaybeUninit::new(static_inner("1")),     // 0000 ... 0000 011 -- 1
			MaybeUninit::uninit(),                   // 0000 ... 0000 100 -- <undef; is a block>
			MaybeUninit::new(static_inner("2")),     // 0000 ... 0000 101 -- 2
			MaybeUninit::uninit(),                   // 0000 ... 0000 110 -- <undef; unassigned>
			MaybeUninit::new(static_inner("3")),     // 0000 ... 0000 111 -- 3
			MaybeUninit::uninit(),                   // 0000 ... 0001 000 -- <undef; no pointer's that small>
			MaybeUninit::new(static_inner("4")),     // 0000 ... 0001 001 -- 4
			MaybeUninit::new(static_inner("true")),  // 0000 ... 0000 010 -- true
			MaybeUninit::new(static_inner("5")),     // 0000 ... 0001 011 -- 5
			MaybeUninit::uninit(),                   // 0000 ... 0001 100 -- <undef; is a block>
			MaybeUninit::new(static_inner("6")),     // 0000 ... 0001 101 -- 6
			MaybeUninit::uninit(),                   // 0000 ... 0001 110 -- <undef; unassigned>
			MaybeUninit::new(static_inner("7")),     // 0000 ... 0001 111 -- 7
			MaybeUninit::uninit(),                   // 0000 ... 0010 000 -- <undef; no pointer's that small>
			MaybeUninit::new(static_inner("8")),     // 0000 ... 0010 001 -- 8
			MaybeUninit::uninit(),                   // 0000 ... 0010 010 -- <undef; unassigned>
			MaybeUninit::new(static_inner("9")),     // 0000 ... 0010 011 -- 9
		];

		#[allow(clippy::unusual_byte_groupings)] // they're this way to make it easy to view
		{
			#[rustfmt::skip]
			debug_assert!(
				   offset != 0b_00_100
				&& offset != 0b_00_110
				&& offset != 0b_01_000
				&& offset != 0b_01_100
				&& offset != 0b_01_110
				&& offset != 0b_10_000
				&& offset != 0b_10_010
			);
		}

		debug_assert!(offset <= LITERAL_MAX_LENGTH);

		KnString(unsafe { INNERS.get_unchecked(offset).as_ptr() }, PhantomData)
	}
}

#[repr(C)]
struct Inner {
	_alignment: ValueAlign,
	flags: AtomicFlags,
	kind: Kind,
}

sa::assert_eq_align!(crate::gc::ValueInner, Inner);
sa::assert_eq_size!(crate::gc::ValueInner, Inner);

// SAFETY: We never deallocate it without flags, and flags are atomicu8. TODO: actual gc
unsafe impl Send for KnString<'_> {}
unsafe impl Send for Inner {}

// SAFETY: We never deallocate it without flags, and flags are atomicu8. TODO: actual gc
unsafe impl Sync for KnString<'_> {}
unsafe impl Sync for Inner {}

const ALLOCATED_FLAG: Flags = Flags::CUSTOM_0;
const SIZE_MASK_FLAG: Flags = Flags::CUSTOM_1.union(Flags::CUSTOM_2).union(Flags::CUSTOM_3);
const SIZE_MASK_SHIFT: u8 = 5;
const MAX_EMBEDDED_LENGTH: usize = (SIZE_MASK_FLAG.bits() >> SIZE_MASK_SHIFT) as usize;

#[repr(C)]
union Kind {
	embedded: [u8; MAX_EMBEDDED_LENGTH],
	alloc: Alloc,
}

const ALLOC_PADDING_ALIGN: usize =
	(if align_of::<*const u8>() >= align_of::<usize>() {
		align_of::<*const u8>()
	} else {
		align_of::<usize>()
	}) - align_of::<u8>() // minus align of flags
;

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct Alloc {
	_padding: MaybeUninit<[u8; ALLOC_PADDING_ALIGN]>,
	ptr: *const u8,
	len: usize,
}

sa::const_assert_eq!(size_of::<Inner>(), ALLOC_VALUE_SIZE_IN_BYTES);
sa::assert_eq_size!(KnString, super::Value);

impl Default for KnString<'_> {
	#[inline]
	fn default() -> Self {
		static EMPTY_INNER: Inner = Inner {
			_alignment: ValueAlign,
			flags: AtomicFlags::new(Flags::IS_STRING.union(Flags::GC_STATIC)),
			kind: Kind { embedded: [0; MAX_EMBEDDED_LENGTH] },
		};

		Self(&raw const EMPTY_INNER, PhantomData)
	}
}

impl Eq for KnString<'_> {}
impl PartialEq for KnString<'_> {
	fn eq(&self, rhs: &Self) -> bool {
		self.as_str() == rhs.as_str()
	}
}

impl PartialEq<KnStr> for KnString<'_> {
	fn eq(&self, rhs: &KnStr) -> bool {
		self.as_str() == rhs.as_str()
	}
}

impl<'gc> KnString<'gc> {
	/// Creates a new [`KnString`] from the given `source`.
	pub fn from_knstr(source: &KnStr, gc: &'gc Gc) -> GcRoot<'gc, Self> {
		match source.len() {
			0 => GcRoot::new_unchecked(Self::default()),

			// SAFETY: we know it's within the bounds because we checked in the `match`
			1..=MAX_EMBEDDED_LENGTH => unsafe { Self::new_embedded(source.as_str(), gc) },

			_ => unsafe { Self::new_alloc(source.to_string(), gc) },
		}
	}

	pub fn new(
		source: String,
		opts: &Options,
		gc: &'gc Gc,
	) -> Result<GcRoot<'gc, Self>, StringError> {
		let _ = KnStr::new(&source, opts)?; // just check for the error.
		Ok(Self::new_unvalidated(source, gc))
	}

	/// Creates a new [`KnString`], without performing any compliance validations.
	///
	/// # Compliance
	/// See [`KnStr::new_unchecked`] for compliance concerns.
	pub fn new_unvalidated(source: String, gc: &'gc Gc) -> GcRoot<'gc, Self> {
		if source.is_empty() {
			return GcRoot::new_unchecked(Self::default());
		}

		// We already are given an allocated pointer, might as well use `new_alloc`
		unsafe { Self::new_alloc(source, gc) }
	}

	pub(super) fn into_raw(self) -> *const ValueInner {
		self.0.cast()
	}

	pub(crate) unsafe fn from_raw(raw: *const ValueInner) -> Self {
		Self(raw.cast(), PhantomData)
	}

	// Allocate the underlying `ValueInner`.
	fn allocate(flags: Flags, gc: &'gc Gc) -> *mut Inner {
		unsafe { gc.alloc_value_inner(Flags::IS_STRING | flags).cast::<Inner>() }
	}

	// SAFETY: `source.len()` needs to be `<= MAX_EMBEDDED_LENGTH`, otherwise we copy off the end.
	unsafe fn new_embedded(source: &str, gc: &'gc Gc) -> GcRoot<'gc, Self> {
		let len = source.len();
		debug_assert!(len <= MAX_EMBEDDED_LENGTH);

		// Allocate the `Inner`.
		let inner = Self::allocate(Flags::new((len as u8) << SIZE_MASK_SHIFT), gc);

		// SAFETY:
		// - `Self::allocate` guarantees `(*inner).kind.embedded` is non-null and properly aligned
		let embedded_ptr = unsafe { (&raw mut (*inner).kind.embedded) }.cast::<u8>();

		// SAFETY
		// - caller guarantees that `source` has at least `len` bytes, so the `embedded_ptr` and
		//   `source.as_ptr()` are exactly `len` bytes.
		// - both are aligned for bytes.
		// - they don't overlap, as we just allocated the embedded pointer.
		unsafe {
			embedded_ptr.copy_from_nonoverlapping(source.as_ptr(), len);
		}

		GcRoot::new(&Self(inner, PhantomData), gc)
	}

	// SAFETY: source.len() cannot be zero
	unsafe fn new_alloc(mut source: String, gc: &'gc Gc) -> GcRoot<'gc, Self> {
		let len = source.len();

		// Allocate the `Inner`.
		let inner = Self::allocate(ALLOCATED_FLAG, gc);

		// SAFETY: `Self::allocate` guarantees it'll be aligned and non-null
		unsafe {
			(&raw mut (*inner).kind.alloc.len).write(len);
		}

		source.shrink_to_fit();

		// SAFETY: `Self::allocate` guarantees it'll be aligned and non-null
		unsafe {
			(&raw mut (*inner).kind.alloc.ptr).write(ManuallyDrop::new(source).as_mut_ptr());
		}

		GcRoot::new(&Self(inner, PhantomData), gc)
	}

	fn flags_and_inner(&self) -> (Flags, *mut Inner) {
		unsafe {
			// TODO: orderings
			((*self.0).flags.load(Ordering::SeqCst), self.0 as _)
		}
	}

	/// Returns the underlying [`KnStr`].
	#[must_use]
	pub fn as_knstr(&self) -> &KnStr {
		let (flags, inner) = self.flags_and_inner();

		unsafe {
			let slice_ptr = if flags.contains(ALLOCATED_FLAG) {
				(&raw const (*inner).kind.alloc.ptr).read()
			} else {
				(*inner).kind.embedded.as_ptr()
			};

			let slice = std::slice::from_raw_parts(slice_ptr, self.len());
			KnStr::new_unvalidated(std::str::from_utf8_unchecked(slice))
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

	#[inline]
	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.len() == 0
	}

	pub fn concat(
		&self,
		other: &KnStr,
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'gc, Self>> {
		let mut me = self.as_str().to_owned();
		me += other.as_str();
		Ok(Self::new(me, opts, gc)?)
	}

	pub fn repeat(
		&self,
		amount: usize,
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'gc, Self>> {
		if self.len().checked_mul(amount).is_none_or(|f| f > isize::MAX as usize) {
			return Err(crate::Error::Todo("bounds too large!".to_string()));
		}

		if amount == 0 || self.is_empty() {
			return Ok(GcRoot::new_unchecked(Self::default()));
		}

		// todo: optimized variant?
		Ok(Self::new(self.as_str().repeat(amount), opts, gc)?)
	}

	#[cfg(feature = "extensions")]
	pub fn split(
		&self,
		by: &KnStr,
		env: &mut Environment<'gc>,
	) -> crate::Result<GcRoot<'gc, List<'gc>>> {
		// Pass an empty sequence in and you just get the chars.
		if by.is_empty() {
			return self.to_list(env);
		}

		env.gc()._pause(); // TODO: is this required?

		let chars = self
			.as_str()
			.split(by.as_str())
			.map(|str| {
				// COMPLIANCE: We're guaranteed that substrings of an already valid string are not
				// going to contain invalid characters, and will not exceed the length limit.
				let chr_string = Self::new_unvalidated(str.to_string(), env.gc());
				unsafe { chr_string.assume_used() }.into() // TODO: safety on this unsafe, idk if it's good.
			})
			.collect::<Vec<_>>();

		// Unfortunately, there's a pathalogical case of overflow here---if you split by a character,
		// and you have an `i32::MAX` amount of that characters in a string, then you end up with
		// `i32::MAX+1`, which can overflow. so we can't use `new_unvalidated`.
		let result = List::new(chars, env.opts(), env.gc())?;

		env.gc()._unpause();

		Ok(result)
	}

	pub fn head(&self, gc: &'gc Gc) -> crate::Result<GcRoot<'gc, Self>> {
		let mut buf = [0; 4];
		let head_string = self
			.chars()
			.next()
			.ok_or(crate::Error::DomainError("empty string for head"))?
			.inner()
			.encode_utf8(&mut buf);

		// COMPLIANCE: Came from a valid encoding, and length is only 4 max.
		Ok(Self::from_knstr(KnStr::new_unvalidated(head_string), gc))
	}

	pub fn tail(&self, gc: &'gc Gc) -> crate::Result<GcRoot<'gc, Self>> {
		let mut chars = self.chars();
		if chars.next().is_none() {
			return Err(crate::Error::DomainError("empty string for tail"));
		}

		// COMPLIANCE: Came from a valid encoding, and length is strictly less
		// than `self`, which is a valid length.
		Ok(Self::from_knstr(chars.as_knstr(), gc))
	}

	pub fn ord(&self) -> crate::Result<Integer> {
		self
			.chars()
			.next()
			.map(Integer::from)
			.ok_or(crate::Error::DomainError("empty string for head"))
	}

	pub fn try_get<I>(&self, index: I, gc: &'gc Gc) -> crate::Result<GcRoot<'gc, Self>>
	where
		I: SliceIndex<str, Output = str>,
	{
		let rest =
			self.get(index).ok_or(crate::Error::DomainError("invalid args for get for str"))?;

		// COMPLIANCE: Came from a valid encoding, and length is less than or
		// equal to that of `self`, which is a valid length.
		Ok(Self::from_knstr(rest, gc))
	}

	pub fn try_set(
		&self,
		start: usize,
		len: usize,
		repl: &KnStr,
		opts: &Options,
		gc: &'gc Gc,
	) -> crate::Result<GcRoot<'gc, Self>> {
		// TODO: optimize this
		let mut s = String::new();
		s.push_str(self.get(..=start).expect("oops?").as_str());
		s.push_str(repl.as_str());
		s.push_str(self.get(start + len..).expect("oops?").as_str());

		Ok(Self::new(s, opts, gc)?)
	}
}

impl std::ops::Deref for KnString<'_> {
	type Target = KnStr;

	fn deref(&self) -> &Self::Target {
		self.as_knstr()
	}
}

impl Debug for KnString<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Debug::fmt(&self.as_knstr(), f)
	}
}

impl Display for KnString<'_> {
	fn fmt(&self, f: &mut Formatter) -> fmt::Result {
		Display::fmt(&self.as_knstr(), f)
	}
}

unsafe impl<'gc> GcSlotable<'gc> for KnString<'gc> {
	const TYPE_FLAGS: Flags = Flags::TYPE_0;

	unsafe fn from_raw(slot: *const GcSlot) -> Self {
		unsafe { Self::from_raw(slot.cast()) }
	}

	fn into_raw(self) -> *const GcSlot {
		self.0.cast()
	}
}

unsafe impl Markable for KnString<'_> {
	unsafe fn mark(&self) {
		// Do nothing, `self` doesn't reference other `GarbageCollected `types.
		// TODO: If we add in "cons" variants and whatnot, then this should be modified
	}
}

unsafe impl Allocated for KnString<'_> {
	unsafe fn deallocate(self) {
		let (flags, inner) = self.flags_and_inner();
		debug_assert!(!flags.contains(Flags::GC_STATIC), "<called deallocate on a static?>");

		// If the string isn't allocated, then just return early.
		if !flags.contains(ALLOCATED_FLAG) {
			return;
		}

		// Free the memory associated with the allocated pointer.
		unsafe {
			let ptr = (&raw mut (*inner).kind.alloc.ptr).read() as *mut u8;
			let len = (&raw mut (*inner).kind.alloc.len).read();
			drop(String::from_raw_parts(ptr, len, len));
		}
	}
}

unsafe impl GarbageCollected for KnString<'_> {
	unsafe fn mark(&self) {
		// Do nothing, `self` doesn't reference other `GarbageCollected `types.
		// TODO: If we add in "cons" variants and whatnot, then this should be modified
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
			let ptr = (&raw mut (*inner).kind.alloc.ptr).read() as *mut u8;
			let len = (&raw mut (*inner).kind.alloc.len).read();
			drop(String::from_raw_parts(ptr, len, len));
		}
	}
}

unsafe impl<'gc> AsValueInner for KnString<'gc> {
	fn as_value_inner(&self) -> *const ValueInner {
		self.0.cast()
	}

	unsafe fn from_value_inner(inner: *const ValueInner) -> Self {
		unsafe { Self::from_raw(inner) }
	}
}

impl NamedType for KnString<'_> {
	#[inline]
	fn type_name(&self) -> &'static str {
		"String"
	}
}

impl ToBoolean for KnString<'_> {
	/// Simply returns `self`.
	#[inline]
	fn to_boolean(&self, _: &mut Environment<'_>) -> crate::Result<Boolean> {
		Ok(!self.is_empty())
	}
}

impl ToInteger for KnString<'_> {
	/// Returns `1` for true and `0` for false.
	#[inline]
	fn to_integer(&self, env: &mut Environment<'_>) -> crate::Result<Integer> {
		Integer::parse_from_str(self.as_str(), env.opts())
	}
}

impl<'gc> ToKnString<'gc> for KnString<'gc> {
	/// Returns `"true"` for true and `"false"` for false.
	#[inline]
	fn to_knstring(&self, _: &mut Environment<'gc>) -> crate::Result<GcRoot<'gc, KnString<'gc>>> {
		// Since `self` is already a part of the gc, then cloning it does nothing.
		Ok(GcRoot::new_unchecked(Self(self.0, PhantomData)))
	}
}

impl<'gc> ToList<'gc> for KnString<'gc> {
	/// Returns an empty list for `false`, and a list with just `self` if true.
	#[inline]
	fn to_list(&self, env: &mut Environment<'gc>) -> crate::Result<GcRoot<'gc, List<'gc>>> {
		env.gc().pause_for(|| {
			let chars = self
				.chars()
				.map(|c| {
					// Compliance: the char was already a valid encoding, and is only up
					// to 4 bytes long.
					let chr_string = Self::new_unvalidated(c.to_string(), env.gc());
					unsafe { chr_string.assume_used() }.into()
				})
				.collect::<Vec<_>>();

			// COMPLIANCE: If `self` is within the container bounds, so is the length of its chars.
			Ok(List::new_unvalidated(chars, env.gc()))
		})
	}
}

impl<'path, 'gc> Parseable<'_, 'path, 'gc> for KnString<'gc> {
	type Output = GcRoot<'gc, Self>;

	fn parse(
		parser: &mut Parser<'_, '_, 'path, 'gc>,
	) -> Result<Option<Self::Output>, ParseError<'path>> {
		let Some(quote) = parser.advance_if(|c| c == '\'' || c == '\"') else {
			return Ok(None);
		};

		let start = parser.location();

		// empty stings are allowed to exist
		let contents = parser.take_while(|c| c != quote).unwrap_or_default();

		if parser.advance_if(quote).is_none() {
			return Err(ParseErrorKind::MissingEndingQuote(quote).error(start));
		}

		let string = KnString::new(contents.to_string(), parser.opts(), parser.gc())
			.map_err(|err| ParseErrorKind::from(err).error(start))?;
		Ok(Some(string))
	}
}
