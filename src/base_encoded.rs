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
    str::{self, FromStr},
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
    /// Convert to the inner T type, consuming self
    pub fn to_inner(self) -> T {
        self.t
    }
}

impl<T, Enc> BaseEncoded<T, Enc>
where
    T: EncodingInfo + Clone + Into<Vec<u8>>,
    Enc: BaseEncoder,
{
    /// Construct a new `BaseEncoded` instance with the given base
    ///
    /// The pairing of the base and the value must be representable. The
    /// `Identity` base passes bytes through unchanged, so it has no
    /// representation for a value whose encoded bytes (`Into<Vec<u8>>`) are
    /// not valid UTF-8; every other base of the multibase table represents
    /// any byte string. Rejecting the pairing here keeps the later render
    /// through `Display` (the encoder-side `to_base_encoded` unwrap)
    /// panic-free for every constructible value.
    ///
    /// # Errors
    ///
    /// Returns [`BaseEncodedError::IdentityInvalidUtf8`] when the base is
    /// `Identity` and the encoded bytes of `t` are not valid UTF-8.
    pub fn new(base: Base, t: T) -> Result<Self, BaseEncodedError> {
        Self::check_unrepresentable(base, &t)?;
        Ok(Self {
            base,
            t,
            enc: PhantomData,
        })
    }

    /// Replace the wrapped value, re-running the unrepresentable-pairing
    /// guard
    ///
    /// The mutable deref of the wrapper was removed, so mutation goes
    /// through here: the method re-runs the guard for the wrapper's base
    /// and replaces the value only when the pairing stays representable.
    /// Together with the guarded construction this keeps the render through
    /// `Display` panic-free for every value reachable through the public
    /// API, the invariant the encoder-side `to_base_encoded` unwrap leans
    /// on.
    ///
    /// # Errors
    ///
    /// Returns [`BaseEncodedError::IdentityInvalidUtf8`] when the base is
    /// `Identity` and the encoded bytes of `t` are not valid UTF-8. On
    /// failure the wrapper keeps its current value.
    pub fn try_set_value(&mut self, t: T) -> Result<(), BaseEncodedError> {
        Self::check_unrepresentable(self.base, &t)?;
        self.t = t;
        Ok(())
    }

    /// Check that the pairing of the base and the value is representable
    ///
    /// The one unrepresentable pairing of the multibase table is the
    /// `Identity` base with a value whose encoded bytes are not valid
    /// UTF-8: the `Identity` base passes bytes through unchanged, so it has
    /// no representation for those bytes. The construction boundary and
    /// the checked mutator both run this guard, which keeps the later
    /// render through `Display` (the encoder-side `to_base_encoded`
    /// unwrap) panic-free for every value reachable through the public
    /// API.
    fn check_unrepresentable(base: Base, t: &T) -> Result<(), BaseEncodedError> {
        if base == Base::Identity {
            let bytes: Vec<u8> = t.clone().into();
            if str::from_utf8(&bytes).is_err() {
                return Err(BaseEncodedError::IdentityInvalidUtf8);
            }
        }
        Ok(())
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

impl<T, Enc> BaseEncoded<T, Enc>
where
    T: EncodingInfo + Clone + Into<Vec<u8>>,
    Enc: BaseEncoder,
{
    /// Construct a new `BaseEncoded` from a value and the base that the
    /// encoder prefers for the value's preferred encoding
    ///
    /// This was the infallible `From<T>` conversion before the construction
    /// boundary started rejecting the unrepresentable pairings: a
    /// caller-controlled preferred encoding could otherwise still wrap a
    /// value the base cannot represent and panic at the later render
    /// through `Display`, so the conversion is fallible now.
    ///
    /// # Errors
    ///
    /// Returns [`BaseEncodedError::IdentityInvalidUtf8`] when the preferred
    /// base resolves to `Identity` and the encoded bytes of `t` are not
    /// valid UTF-8.
    pub fn from_preferred(t: T) -> Result<Self, Error> {
        Self::new(Enc::preferred_encoding(T::preferred_encoding()), t).map_err(Error::from)
    }
}

impl<T, Enc> TryFrom<&str> for BaseEncoded<T, Enc>
where
    T: EncodingInfo + Clone + Into<Vec<u8>> + for<'a> TryFrom<&'a [u8]>,
    Enc: BaseEncoder,
{
    type Error = Error;

    fn try_from(s: &str) -> Result<Self, Self::Error> {
        match Enc::from_base_encoded(s) {
            Ok(decodings) => {
                for (base, v) in decodings {
                    if let Ok(t) = T::try_from(v.as_slice()) {
                        return Self::new(base, t).map_err(Error::from);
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
    T: EncodingInfo + Clone + Into<Vec<u8>> + for<'a> TryFrom<&'a [u8]>,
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

    impl From<Num> for Vec<u8> {
        fn from(n: Num) -> Self {
            n.0.to_be_bytes().to_vec()
        }
    }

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
        let b16 = BaseEncoded::<Num, MultibaseEncoder>::new(Base::Base16Lower, Num(5)).unwrap();
        let b32 = BaseEncoded::<Num, MultibaseEncoder>::new(Base::Base32Lower, Num(5)).unwrap();

        // The wrappers carry the same inner value under two bases:
        // PartialEq says false, so the order is not Equal. 'f' sorts after
        // 'b'.
        assert!(!b16.eq(&b32));
        assert_eq!(b16.cmp(&b32), Ordering::Greater);
        assert_eq!(b32.cmp(&b16), Ordering::Less);
        assert_eq!(b16.partial_cmp(&b32), Some(Ordering::Greater));

        // One base and one value: Equal, and PartialEq agrees.
        let b16_2 = BaseEncoded::<Num, MultibaseEncoder>::new(Base::Base16Lower, Num(5)).unwrap();
        assert!(b16.eq(&b16_2));
        assert_eq!(b16.cmp(&b16_2), Ordering::Equal);
    }
}
