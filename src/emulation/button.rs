//! RetroPad controller button identifiers and conversions between wire labels and numeric IDs.
//!
//! String parsing is case-sensitive and accepts the uppercase controller labels. Unsupported
//! values map to the `Invalid` sentinel rather than returning a conversion error.

/// Controller button identifiers matching the numeric RetroPad button mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    /// Face button A.
    A = 8,
    /// Face button B.
    B = 0,
    /// Face button X.
    X = 9,
    /// Face button Y.
    Y = 1,

    /// Start button.
    Start = 3,
    /// Select button.
    Select = 2,

    /// Directional pad up.
    Up = 4,
    /// Directional pad down.
    Down = 5,
    /// Directional pad left.
    Left = 6,
    /// Directional pad right.
    Right = 7,

    /// Left shoulder button.
    L = 10,
    /// Right shoulder button.
    R = 11,

    /// Sentinel for an unsupported or unrecognized button.
    Invalid = 255,
}
impl Button {
    /// Returns the controller's wire label, or `Invalid` for the sentinel.
    pub const fn asStr(self) -> &'static str {
        // Self names the Button type. The selected match arm is the return value here; no explicit
        // return or break is needed.
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::X => "X",
            Self::Y => "Y",

            Self::Start => "START",
            Self:: Select => "SELECT",

            Self::Up => "UP",
            Self::Down => "DOWN",
            Self::Left => "LEFT",
            Self::Right => "RIGHT",

            Self::L => "L",
            Self::R => "R",

            Self::Invalid => "Invalid",
        }
    }
}
/// Parses a case-sensitive controller label; unsupported labels become `Invalid`.
impl From<&str> for Button {
    fn from(input: &str) -> Self {
        match input {
            "A"      => Self::A,
            "B"      => Self::B,
            "X"      => Self::X,
            "Y"      => Self::Y,
            "START"  => Self::Start,
            "SELECT" => Self::Select,
            "UP"     => Self::Up,
            "DOWN"   => Self::Down,
            "LEFT"   => Self::Left,
            "RIGHT"  => Self::Right,
            "L"      => Self::L,
            "R"      => Self::R,
            _        => Self::Invalid,
        }
    }
}

/// Parses an owned controller label using the same rules as the borrowed string conversion.
impl From<String> for Button {
    fn from(input: String) -> Self {
        // String owns its UTF-8 storage; as_str() borrows a &str view of it. Reuse the &str
        // implementation instead of repeating the mapping.
        Self::from(input.as_str())
    }
}
/// Converts a button to its numeric RetroPad identifier, including the invalid sentinel.
impl From<Button> for i32 {
    fn from(button: Button) -> Self {
        // as casts the enum to its assigned numeric discriminant; the From implementation also
        // enables .into() at call sites expecting i32.
        button as i32
    }
}

/// Maps the numeric identifier to a supported button, or `Invalid` for an unknown value.
impl From<u8> for Button {
    fn from(input: u8) -> Self {
        // x if x == ... is a match guard: it checks the numeric ID against the enum's explicit
        // discriminant. _ is the fallback for all unrecognized inputs.
        match input {
            x if x == Self::A      as u8 => Self::A,
            x if x == Self::B      as u8 => Self::B,
            x if x == Self::X      as u8 => Self::X,
            x if x == Self::Y      as u8 => Self::Y,
            x if x == Self::Start  as u8 => Self::Start,
            x if x == Self::Select as u8 => Self::Select,
            x if x == Self::Up     as u8 => Self::Up,
            x if x == Self::Down   as u8 => Self::Down,
            x if x == Self::Left   as u8 => Self::Left,
            x if x == Self::Right  as u8 => Self::Right,
            x if x == Self::L      as u8 => Self::L,
            x if x == Self::R      as u8 => Self::R,
            _                                => Self::Invalid,
        }
    }
}
