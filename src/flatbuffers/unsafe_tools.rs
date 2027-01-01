//! Unsafe utility functions for working with flatbuffers and other low-level operations.

use crate::filters::flatbuffer_generated::fb;

use std::panic::{RefUnwindSafe, UnwindSafe};

// Minimum alignment for the beginning of the flatbuffer data.
pub(crate) const MIN_ALIGNMENT: usize = 8;

// FlatBuffers store scalars little-endian. On big-endian hosts, keep the
// typed vector so both binary search and iteration decode each value.
#[cfg(target_endian = "big")]
pub(crate) type ScalarIndex<'a, T> = flatbuffers::Vector<'a, T>;
#[cfg(target_endian = "little")]
pub(crate) type ScalarIndex<'a, T> = &'a [T];

#[cfg(target_endian = "big")]
#[inline(always)]
pub(crate) fn scalar_index<T>(vector: flatbuffers::Vector<'_, T>) -> ScalarIndex<'_, T> {
    vector
}

#[cfg(target_endian = "little")]
/// A scalar that can be borrowed directly from the wire on little-endian hosts.
///
/// # Safety
/// All bit patterns must be valid and the layout must match FlatBuffers.
pub(crate) unsafe trait IndexScalar: Copy {}

// SAFETY: these fixed-width unsigned integers have no invalid representations.
#[cfg(target_endian = "little")]
unsafe impl IndexScalar for u32 {}
#[cfg(target_endian = "little")]
unsafe impl IndexScalar for u64 {}

#[cfg(target_endian = "little")]
#[inline(always)]
pub(crate) fn scalar_index<T: IndexScalar>(
    vector: flatbuffers::Vector<'_, T>,
) -> ScalarIndex<'_, T> {
    let bytes = vector.bytes();

    const fn static_assert_alignment<T>() {
        // We can't use T with the size more than MIN_ALIGNMENT.
        // Since the beginning of flatbuffer data is aligned to that size,
        // the alignment of the data must be a divisor of MIN_ALIGNMENT.
        assert!(MIN_ALIGNMENT.is_multiple_of(std::mem::size_of::<T>()));
    }
    const { static_assert_alignment::<T>() };

    assert!(bytes.len().is_multiple_of(std::mem::size_of::<T>()));
    assert!((bytes.as_ptr() as usize).is_multiple_of(std::mem::align_of::<T>()));
    // SAFETY: IndexScalar guarantees the representation, alignment and size
    // were checked above, and the slice borrows the original vector data.
    unsafe {
        std::slice::from_raw_parts(
            bytes.as_ptr() as *const T,
            bytes.len() / std::mem::size_of::<T>(),
        )
    }
}

// A safe wrapper around the flatbuffer data.
// It could be constructed from raw data (includes the flatbuffer verification)
// or from a builder that have just been used to construct the flatbuffer
// Invariants:
// 1. self.data() is a flatbuffer root safe to read without the verifier. It was checked in
//    `from_raw` or `from_owned_bytes`, or accepted by `Engine::deserialize` or
//    `Engine::deserialize_from_owner` after the same-version DAT checksum matched.
// 2. self.data() is aligned to MIN_ALIGNMENT bytes.
//    This is necessary for scalar_index.
pub(crate) type BytesOwner = Box<dyn AsRef<[u8]> + Send + Sync>;

pub(crate) struct VerifiedFlatbufferMemory {
    // The buffer containing the flatbuffer data.
    raw_data: BytesOwner,

    // The offset of the data in the buffer.
    // Must be aligned to MIN_ALIGNMENT bytes.
    start: usize,
}

/// Required for `Engine: UnwindSafe`.
impl UnwindSafe for VerifiedFlatbufferMemory {}
/// Required for `Engine: UnwindSafe`.
impl RefUnwindSafe for VerifiedFlatbufferMemory {}

impl VerifiedFlatbufferMemory {
    pub(crate) fn from_raw(data: &[u8]) -> Result<Self, flatbuffers::InvalidFlatbuffer> {
        Self::from_raw_unchecked(data).verified()
    }

    // Creates a new VerifiedFlatbufferMemory from a builder.
    // Skip the verification, the builder must contains a valid FilterList.
    pub(crate) fn from_builder(builder: flatbuffers::FlatBufferBuilder<'_>) -> Self {
        Self::from_raw_unchecked(builder.finished_data())
    }

    // Aligns `data` and wraps it without running the FlatBuffer verifier.
    // The caller must already know `data` satisfies invariant 1.
    pub(crate) fn from_raw_unchecked(data: &[u8]) -> Self {
        let mut vec = Vec::with_capacity(data.len() + MIN_ALIGNMENT);
        let shift = vec.as_ptr() as usize % MIN_ALIGNMENT;

        let start = if shift == 0 {
            0
        } else {
            let shift = vec.as_ptr() as usize % MIN_ALIGNMENT;
            let padding = MIN_ALIGNMENT - shift;
            assert!(vec.capacity() >= padding);
            vec.splice(0..0, vec![0u8; padding]);
            padding
        };

        vec.extend_from_slice(data);
        assert!((vec.as_ptr() as usize + start).is_multiple_of(MIN_ALIGNMENT));

        let memory = Self {
            raw_data: Box::new(vec),
            start,
        };
        assert!((memory.data().as_ptr() as usize).is_multiple_of(MIN_ALIGNMENT));
        memory
    }

    // Uses `raw_data[start..]` in place if it is aligned to MIN_ALIGNMENT bytes, copies otherwise.
    pub(crate) fn from_owned_bytes(
        raw_data: BytesOwner,
        start: usize,
    ) -> Result<Self, flatbuffers::InvalidFlatbuffer> {
        Self::from_owned_bytes_unchecked(raw_data, start).verified()
    }

    // The caller must already know the data satisfies invariant 1.
    pub(crate) fn from_owned_bytes_unchecked(raw_data: BytesOwner, start: usize) -> Self {
        let data = &(*raw_data).as_ref()[start..];
        if !(data.as_ptr() as usize).is_multiple_of(MIN_ALIGNMENT) {
            return Self::from_raw_unchecked(data);
        }
        Self { raw_data, start }
    }

    // Verify that the data is a valid flatbuffer.
    fn verified(self) -> Result<Self, flatbuffers::InvalidFlatbuffer> {
        #[cfg(test)]
        root_as_engine_calls::record();
        let _ = fb::root_as_engine(self.data())?;

        Ok(self)
    }

    pub(crate) fn root(&self) -> fb::Engine<'_> {
        unsafe { fb::root_as_engine_unchecked(self.data()) }
    }

    pub fn data(&self) -> &[u8] {
        &(*self.raw_data).as_ref()[self.start..]
    }
}

#[cfg(test)]
pub(crate) mod root_as_engine_calls {
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn record() {
        COUNT.set(COUNT.get() + 1);
    }

    pub(crate) fn count() -> usize {
        COUNT.get()
    }
}
