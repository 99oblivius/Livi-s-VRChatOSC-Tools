use std::fmt;

#[allow(dead_code)]
#[derive(strum_macros::Display)]
pub(crate) enum Direction { Forward, Backward, Left, Right }

#[allow(dead_code)]
#[derive(strum_macros::Display)]
pub(crate) enum Side { Left, Right }

#[allow(dead_code)]
pub(crate) enum OscButton {
    Move(Direction),
    Look(Side),
    Comfort(Side),
    Use(Side),
    Drop(Side),
    Grab(Side),
    QuickMenuToggle(Side),
}

impl fmt::Display for OscButton {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OscButton::Move(dir) => write!(f, "/input/Move{}", dir),
            OscButton::Look(side) => write!(f, "/input/Look{}", side),
            OscButton::Comfort(side) => write!(f, "/input/Comfort{}", side),
            OscButton::Use(side) => write!(f, "/input/Use{}", side),
            OscButton::Drop(side) => write!(f, "/input/Drop{}", side),
            OscButton::Grab(side) => write!(f, "/input/Grab{}", side),
            OscButton::QuickMenuToggle(side) => write!(f, "/input/QuickMenuToggle{}", side),
        }
    }
}