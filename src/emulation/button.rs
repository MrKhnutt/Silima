#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Button {
    A = 8,
    B = 0,
    X = 9,
    Y = 1,

    Start = 3,
    Select = 2,

    Up = 4,
    Down = 5,
    Left = 6,
    Right = 7,

    L = 10,
    R = 11,

    Invalid = 255,
}
impl Button {
    pub const fn asStr(self) -> &'static str {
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

impl From<String> for Button {
    fn from(input: String) -> Self {
        Self::from(input.as_str())
    }
}
impl From<Button> for i32 {
    fn from(button: Button) -> Self {
        button as i32
    }
}

impl From<u8> for Button {
    fn from(input: u8) -> Self {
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
