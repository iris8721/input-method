use bytemuck::{Pod, Zeroable};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(transparent)]
pub struct KeyFlags(u16);

impl KeyFlags {
    pub const GAMEPAD: Self = Self(1 << 0);
    pub const TOUCH: Self = Self(1 << 1);
    pub const MOUSE_BUTTON: Self = Self(1 << 2);
    pub const MODIFIER: Self = Self(1 << 3);
    pub const NOT_BLUEPRINT_BINDABLE: Self = Self(1 << 4);
    pub const AXIS_1D: Self = Self(1 << 5);
    pub const AXIS_3D: Self = Self(1 << 6);
    pub const UPDATE_AXIS_WITHOUT_SAMPLES: Self = Self(1 << 7);
    pub const NOT_ACTION_BINDABLE: Self = Self(1 << 8);
    pub const DEPRECATED: Self = Self(1 << 9);
    pub const BUTTON_AXIS: Self = Self(1 << 10);
    pub const AXIS_2D: Self = Self(1 << 11);
    pub const GESTURE: Self = Self(1 << 12);
    pub const VIRTUAL: Self = Self(1 << 13);

    pub const fn from_bits_retain(bits: u16) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum InputAxisType {
    None,
    Button,
    Axis1D,
    Axis2D,
    Axis3D,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PairedAxis {
    Unpaired,
    X,
    Y,
    Z,
}

#[derive(Debug, Clone, Copy, Default, Zeroable, Pod)]
#[repr(C)]
pub struct Vector2 {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, Default, Zeroable, Pod)]
#[repr(C)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Debug, Clone, Copy, Default, Zeroable, Pod)]
#[repr(C)]
pub struct ArrayHeader {
    pub data: u64,
    pub len: u32,
    pub capacity: u32,
}

#[derive(Debug, Clone, Copy, Default, Zeroable, Pod)]
#[repr(C)]
pub struct Key {
    pub name: i32,
    pub _align: [u8; 4],
    pub details: u64,
    pub _reserved: [u8; 8],
}

#[derive(Debug, Clone, Copy, Zeroable, Pod)]
#[repr(C)]
pub struct KeyState {
    pub raw_value: Vector3,
    pub value: Vector3,
    pub last_transition_time: f32,
    pub flags: u8,
    pub sample_count: u8,
    pub _reserved: [u8; 2],
    pub event_counts: [ArrayHeader; 5],
    pub event_accumulators: [ArrayHeader; 5],
    pub raw_value_accumulator: Vector3,
    pub _tail: [u8; 4],
}

#[derive(Debug, Clone, Copy, Zeroable, Pod)]
#[repr(C)]
pub struct KeyDetails {
    pub key: Key,
    pub paired_axis: u8,
    pub _paired_axis_align: [u8; 7],
    pub paired_axis_key: Key,
    pub virtual_key: Key,
    pub menu_category: u64,
    pub attributes: [u8; 2],
    pub axis_type: u8,
    pub _long_name_align: [u8; 5],
    pub long_display_name: u64,
    pub _long_name_storage: [u8; 16],
    pub short_display_name: u64,
    pub _short_name_storage: [u8; 16],
}

pub mod offsets {
    pub const PLAYER_INPUT: u64 = 0x3e8;
    pub const INVERTED_AXIS: u64 = 0x1a0;
    pub const KEY_STATE_MAP: u64 = INVERTED_AXIS + 0x40;
    pub const INPUT_YAW_SCALE: u64 = 0x4c8;
}
