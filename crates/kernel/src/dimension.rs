//! The closed dimensional shapes understood by expressions. Posted quantities
//! retain their single commodity; a price is an exact natural ratio.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Period {
    Month,
    Year,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum Dim<C> {
    Number,
    Of(C),
    Per(C, C),
    Rate(C, Period),
    Any,
}
impl<C: Copy + Eq> Dim<C> {
    pub fn map<T>(self, mut f: impl FnMut(C) -> T) -> Dim<T> {
        match self {
            Self::Number => Dim::Number,
            Self::Of(unit) => Dim::Of(f(unit)),
            Self::Per(unit, per) => Dim::Per(f(unit), f(per)),
            Self::Rate(unit, period) => Dim::Rate(f(unit), period),
            Self::Any => Dim::Any,
        }
    }
    pub fn plus(self, other: Self) -> Option<Self> {
        (self == other).then_some(self)
    }
    pub fn times(self, other: Self) -> Option<Self> {
        match (self, other) {
            (Self::Number, dim) | (dim, Self::Number) => Some(dim),
            (Self::Per(unit, per), Self::Of(of)) | (Self::Of(of), Self::Per(unit, per))
                if per == of =>
            {
                Some(Self::Of(unit))
            }
            _ => None,
        }
    }
    pub fn over(self, other: Self) -> Option<Self> {
        match (self, other) {
            (dim, Self::Number) => Some(dim),
            (a, b) if a == b && a != Self::Any => Some(Self::Number),
            (Self::Of(unit), Self::Of(of)) => Some(Self::Per(unit, of)),
            (Self::Of(unit), Self::Per(over, per)) if unit == over => Some(Self::Of(per)),
            _ => None,
        }
    }
}
