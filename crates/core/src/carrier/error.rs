//! Error types for the carrier layer (pure `no_std`, implementing [`core::error::Error`]).

use core::fmt;

/// Error returned when a fixed-capacity carrier does not have enough bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CapacityError {
    /// Exact total number of bytes required (never truncated).
    pub required: usize,
    /// Maximum byte capacity of the target carrier.
    pub capacity: usize,
}

impl CapacityError {
    /// Constructs a capacity error.
    #[must_use]
    #[inline]
    pub const fn new(required: usize, capacity: usize) -> Self {
        Self { required, capacity }
    }
}

impl fmt::Display for CapacityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "capacity exceeded: required {} bytes, capacity is {} bytes",
            self.required, self.capacity
        )
    }
}

impl core::error::Error for CapacityError {}

/// Failure reason when constructing or writing to a [`FixedAsciiStr`](super::FixedAsciiStr).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FixedAsciiError {
    /// Input contains a `0x00` NUL byte, violating the trailing-zero padding invariant.
    ContainsNul {
        /// Byte offset of the first NUL byte in the input.
        offset: usize,
    },
    /// Input contains a non-7-bit ASCII byte (`>= 0x80`).
    NonAscii {
        /// Byte offset of the first non-ASCII byte in the input.
        offset: usize,
        /// The invalid raw byte value.
        byte: u8,
    },
    /// Input length exceeds the target fixed-capacity carrier.
    Capacity(CapacityError),
}

impl From<CapacityError> for FixedAsciiError {
    #[inline]
    fn from(err: CapacityError) -> Self {
        Self::Capacity(err)
    }
}

impl fmt::Display for FixedAsciiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::ContainsNul { offset } => {
                write!(f, "input contains NUL byte at offset {offset}")
            }
            Self::NonAscii { offset, byte } => {
                write!(
                    f,
                    "input contains non-ASCII byte 0x{byte:02x} at offset {offset}"
                )
            }
            Self::Capacity(err) => err.fmt(f),
        }
    }
}

impl core::error::Error for FixedAsciiError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Capacity(err) => Some(err),
            Self::ContainsNul { .. } | Self::NonAscii { .. } => None,
        }
    }
}
