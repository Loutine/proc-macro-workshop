pub struct ZeroMod8 {}
pub struct OneMod8 {}
pub struct TwoMod8 {}
pub struct ThreeMod8 {}
pub struct FourMod8 {}
pub struct FiveMod8 {}
pub struct SixMod8 {}
pub struct SevenMod8 {}
pub trait TotalSizeIsMultipleOfEightBits {
    type Check;
}
impl TotalSizeIsMultipleOfEightBits for ZeroMod8 {
    type Check = ();
}

pub struct Mod8<const N: usize> {}
pub trait Mod8Kind {
    type Output;
}

impl Mod8Kind for Mod8<0> {
    type Output = ZeroMod8;
}
impl Mod8Kind for Mod8<1> {
    type Output = OneMod8;
}
impl Mod8Kind for Mod8<2> {
    type Output = TwoMod8;
}
impl Mod8Kind for Mod8<3> {
    type Output = ThreeMod8;
}
impl Mod8Kind for Mod8<4> {
    type Output = FourMod8;
}
impl Mod8Kind for Mod8<5> {
    type Output = FiveMod8;
}
impl Mod8Kind for Mod8<6> {
    type Output = SixMod8;
}
impl Mod8Kind for Mod8<7> {
    type Output = SevenMod8;
}

pub trait DiscriminantInRange {
    type Check;
}

pub struct True {}
pub struct False {}

impl DiscriminantInRange for True {
    type Check = ();
}

pub struct RangeCheck<const I: bool> {}

pub trait RangeCheckKind {
    type Result;
}

impl RangeCheckKind for RangeCheck<true> {
    type Result = True;
}
impl RangeCheckKind for RangeCheck<false> {
    type Result = False;
}
