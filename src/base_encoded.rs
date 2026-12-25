// SPDX-License-Identifier: Apache-2.0
use crate::{
    BaseEncoder, EncodingInfo, Error, MultibaseEncoder, error::BaseEncodedError, prelude::Base,
};
#[cfg(not(feature = "std"))]
use alloc::vec::Vec;
use core::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    marker::PhantomData,
    ops,
    str::FromStr,
};

/// Smart pointer for multibase encoded data. This supports encoding to and
/// decoding from multibase encoding strings using [`TryFrom<&str>`] and
/// `to_string()` (via [`fmt::Display`])
#[derive(Clone)]
pub struct BaseEncoded<T, Enc = MultibaseEncoder>
where
    T: EncodingInfo + ?Sized,
    Enc: BaseEncoder,
{
    pub(crate) enc: PhantomData<Enc>,
    pub(crate) base: Base,
    pub(crate) t: T,
}

impl<T, Enc> BaseEncoded<T, Enc>
where
    T: EncodingInfo,
    Enc: BaseEncoder,
{
    /// Construct a new `BaseEncoded` instance with the given base
    pub const fn new(base: Base, t: T) -> Self {
        Self {
            base,
            t,
            enc: PhantomData,
        }
    }

    /// Convert to the inner T type, consuming self
    pub fn to_inner(self) -> T {
        self.t
    }
}

impl<T, Enc> EncodingInfo for BaseEncoded<T, Enc>
where
    T: EncodingInfo,
    Enc: BaseEncoder,
{
    /// Return the encoding hint for the contained type
    fn preferred_encoding() -> Base {
        // give the BaseEncoder a chance to overrule the inner type's preferred encoding
        Enc::preferred_encoding(T::preferred_encoding())
    }

    /// Return the encoding used to encode the contained object
    fn encoding(&self) -> Base {
        self.base
    }
}

impl<T, Enc> From<T> for BaseEncoded<T, Enc>
where
    T: EncodingInfo,
    Enc: BaseEncoder,
{
    fn from(t: T) -> Self {
        // give the BaseEncoder a chance to overrule the inner type's preferred encoding
        Self::new(Enc::preferred_encoding(T::preferred_encoding()), t)
    }
}

impl<T, Enc> TryFrom<&str> for BaseEncoded<T, Enc>
where
    T: EncodingInfo + for<'a> TryFrom<&'a [u8]>,
    Enc: BaseEncoder,
{
    type Error = Error;

    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match Enc::from_base_encoded(s) {
            Ok(decodings) => {
                for (base, v) in decodings {
                    if let Ok(t) = T::try_from(v.as_slice()) {
                        return Ok(Self {
                            base,
                            t,
                            enc: PhantomData,
                        });
                    }
                }
                Err(BaseEncodedError::ValueFailed.into())
            }
            Err(e) => Err(e),
        }
    }
}

impl<T, Enc> FromStr for BaseEncoded<T, Enc>
where
    T: EncodingInfo + for<'a> TryFrom<&'a [u8]>,
    Enc: BaseEncoder,
{
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s)
    }
}

impl<T, Enc> PartialEq<Self> for BaseEncoded<T, Enc>
where
    T: EncodingInfo + PartialEq<T> + ?Sized,
    Enc: BaseEncoder,
{
    fn eq(&self, other: &Self) -> bool {
        self.base == other.base && self.t == other.t
    }
}

impl<T, Enc> PartialOrd<Self> for BaseEncoded<T, Enc>
where
    T: EncodingInfo + PartialEq<T> + PartialOrd<T> + ?Sized,
    Enc: BaseEncoder,
{
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        // The total order agrees with PartialEq, which carries the base:
        // the multibase prefix code of the base compares first, then the
        // inner value. One wire value carries one base, so wrappers of one
        // inner value under two bases are distinct values and never order
        // as Equal.
        match self.base.code().partial_cmp(&other.base.code()) {
            Some(Ordering::Equal) => self.t.partial_cmp(&other.t),
            other => other,
        }
    }
}

impl<T, Enc> Eq for BaseEncoded<T, Enc>
where
    T: EncodingInfo + Eq + ?Sized,
    Enc: BaseEncoder,
{
}

impl<T, Enc> Ord for BaseEncoded<T, Enc>
where
    T: EncodingInfo + Eq + PartialOrd<T> + Ord + ?Sized,
    Enc: BaseEncoder,
{
    fn cmp(&self, other: &Self) -> Ordering {
        // See PartialOrd: the multibase prefix code of the base compares
        // first, then the inner value, in agreement with PartialEq.
        (self.base.code(), &self.t).cmp(&(other.base.code(), &other.t))
    }
}

impl<T, Enc> Hash for BaseEncoded<T, Enc>
where
    T: EncodingInfo + Clone + Into<Vec<u8>>,
    Enc: BaseEncoder,
{
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Hash the raw encoded bytes directly instead of going through
        // `Display` (which would allocate a `String` and format the base
        // encoding). This still allocates a `Vec<u8>` for the `Into`
        // conversion but avoids the much more expensive `Display` + `String`
        // formatting path.
        let bytes: Vec<u8> = self.t.clone().into();
        bytes.as_slice().hash(state);
        self.base.hash(state);
    }
}

impl<T, Enc> ops::Deref for BaseEncoded<T, Enc>
where
    T: EncodingInfo,
    Enc: BaseEncoder,
{
    type Target = T;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.t
    }
}

impl<T, Enc> ops::DerefMut for BaseEncoded<T, Enc>
where
    T: EncodingInfo,
    Enc: BaseEncoder,
{
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.t
    }
}

impl<T, Enc> fmt::Display for BaseEncoded<T, Enc>
where
    T: EncodingInfo + Clone + Into<Vec<u8>>,
    Enc: BaseEncoder,
{
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // Note: the pre-fix path was `self.t.clone().into()` which allocates
        // a `Vec<u8>`. A zero-allocation `AsRef<[u8]>` path would require
        // adding that bound to `T`, which is breaking for types like
        // `Varuint<T>` whose inner value is not a contiguous byte buffer.
        // The `Hash` impl below has been optimised to avoid going through
        // `Display`/`String`; this `Display` impl retains the single
        // `Vec<u8>` allocation required to hand `&[u8]` to the base encoder.
        write!(
            f,
            "{}",
            Enc::to_base_encoded(self.base, &self.t.clone().into())
        )
    }
}

impl<T, Enc> fmt::Debug for BaseEncoded<T, Enc>
where
    T: fmt::Debug + EncodingInfo,
    Enc: BaseEncoder,
{
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} - {:?}", Enc::debug_string(self.base), self.t)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::MultibaseEncoder;

    /// A test-local inner value that carries a total order, so the Ord of
    /// `BaseEncoded` resolves on itself and not through the Deref target.
    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct Num(u64);

    impl EncodingInfo for Num {
        fn preferred_encoding() -> Base {
            Base::Base16Lower
        }

        fn encoding(&self) -> Base {
            Base::Base16Lower
        }
    }

    // MU-06

    #[test]
    fn test_ord_carries_the_base() {
        let b16 = BaseEncoded::<Num, MultibaseEncoder>::new(Base::Base16Lower, Num(5));
        let b32 = BaseEncoded::<Num, MultibaseEncoder>::new(Base::Base32Lower, Num(5));

        // The wrappers carry the same inner value under two bases:
        // PartialEq says false, so the order is not Equal. 'f' sorts after
        // 'b'.
        assert!(!b16.eq(&b32));
        assert_eq!(b16.cmp(&b32), Ordering::Greater);
        assert_eq!(b32.cmp(&b16), Ordering::Less);
        assert_eq!(b16.partial_cmp(&b32), Some(Ordering::Greater));

        // One base and one value: Equal, and PartialEq agrees.
        let b16_2 = BaseEncoded::<Num, MultibaseEncoder>::new(Base::Base16Lower, Num(5));
        assert!(b16.eq(&b16_2));
        assert_eq!(b16.cmp(&b16_2), Ordering::Equal);
    }
}
