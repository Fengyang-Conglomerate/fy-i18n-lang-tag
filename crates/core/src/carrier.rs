//! Foundational text carriers: a strictly `N`-byte, `no_std` stack-allocated fixed-capacity
//! non-NUL ASCII string [`FixedAsciiStr`], a 24-byte small-string-optimized (SSO) carrier
//! [`SmallAscii`] under `alloc`, and capacity/carrier error types.

mod error;
mod fixed_ascii_str;
#[cfg(feature = "alloc")]
mod small_ascii;

pub use error::{CapacityError, FixedAsciiError};
pub use fixed_ascii_str::FixedAsciiStr;
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub use small_ascii::SmallAscii;
