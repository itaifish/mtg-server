//! Conversions between engine types and API types. The engine types come from
//! `mtg-engine` and the API types from `mtg-server-sdk`, so Rust does not let
//! this crate implement `From` or `TryFrom` between them.

/// Builds `Self` from `T`, the way `From` does.
pub trait Convert<T>: Sized {
    fn convert(value: T) -> Self;
}

/// Calls `Convert` from the source value, the way `Into` calls `From`.
pub trait ConvertInto<U> {
    fn convert_into(self) -> U;
}

impl<T, U: Convert<T>> ConvertInto<U> for T {
    fn convert_into(self) -> U {
        U::convert(self)
    }
}

/// Builds `Self` from `T` or fails, the way `TryFrom` does.
pub trait TryConvert<T>: Sized {
    type Error;

    fn try_convert(value: T) -> Result<Self, Self::Error>;
}

/// Calls `TryConvert` from the source value, the way `TryInto` calls `TryFrom`.
pub trait TryConvertInto<U> {
    type Error;

    fn try_convert_into(self) -> Result<U, Self::Error>;
}

impl<T, U: TryConvert<T>> TryConvertInto<U> for T {
    type Error = U::Error;

    fn try_convert_into(self) -> Result<U, U::Error> {
        U::try_convert(self)
    }
}
