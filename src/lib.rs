mod types;

pub use types::{
    offsets, ArrayHeader, InputAxisType, Key, KeyDetails, KeyFlags, KeyState, PairedAxis, Vector2,
    Vector3,
};

use bytemuck::{bytes_of, bytes_of_mut, Pod, Zeroable};
use std::fmt;
use std::mem::{offset_of, size_of};

pub trait Memory {
    type Error;

    fn is_valid(&self, address: u64, len: usize) -> bool;
    fn read(&self, address: u64, output: &mut [u8]) -> Result<(), Self::Error>;
    fn write(&self, address: u64, input: &[u8]) -> Result<(), Self::Error>;
}

#[derive(Debug)]
pub enum Error<E> {
    Memory(E),
    InvalidAddress(u64),
    InvalidLayout,
    MouseAxesNotFound,
}

impl<E: fmt::Display> fmt::Display for Error<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory(error) => error.fmt(formatter),
            Self::InvalidAddress(address) => write!(formatter, "invalid address {address:#x}"),
            Self::InvalidLayout => formatter.write_str("invalid input-state layout"),
            Self::MouseAxesNotFound => formatter.write_str("mouse axes were not found"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for Error<E> {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseDelta {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy)]
struct AxisCache {
    player_input: u64,
    mouse_x: u64,
    mouse_y: u64,
}

pub struct InputMethod<M> {
    memory: M,
    axes: Option<AxisCache>,
}

impl<M: Memory> InputMethod<M> {
    pub fn new(memory: M) -> Self {
        Self { memory, axes: None }
    }

    pub fn memory(&self) -> &M {
        &self.memory
    }

    pub fn memory_mut(&mut self) -> &mut M {
        &mut self.memory
    }

    pub fn into_memory(self) -> M {
        self.memory
    }

    pub fn clear_cache(&mut self) {
        self.axes = None;
    }

    pub fn inject_mouse_delta(
        &mut self,
        player_controller: u64,
        delta: MouseDelta,
    ) -> Result<bool, Error<M::Error>> {
        if delta == MouseDelta::default() {
            return Ok(false);
        }

        let player_input =
            self.read_value::<u64>(checked_add(player_controller, offsets::PLAYER_INPUT)?)?;
        self.ensure_valid(player_input, size_of::<ArrayHeader>())?;

        let axes = match self.axes.filter(|cache| cache.player_input == player_input) {
            Some(cache) => cache,
            None => {
                let cache = self.find_mouse_axes(player_input)?;
                self.axes = Some(cache);
                cache
            }
        };

        let scale =
            self.read_value::<Vector2>(checked_add(player_controller, offsets::INPUT_YAW_SCALE)?)?;
        let x = scaled_delta(delta.x, scale.x * 4.0);
        let y = scaled_delta(delta.y, scale.y * -4.0);
        let mut changed = false;

        if x != 0 {
            self.update_axis(axes.mouse_x, x)?;
            changed = true;
        }
        if y != 0 {
            self.update_axis(axes.mouse_y, y)?;
            changed = true;
        }

        Ok(changed)
    }

    fn find_mouse_axes(&self, player_input: u64) -> Result<AxisCache, Error<M::Error>> {
        let map =
            self.read_value::<ArrayHeader>(checked_add(player_input, offsets::KEY_STATE_MAP)?)?;
        let pair_size = size_of::<Key>() + size_of::<KeyState>();
        let byte_len = (map.len as usize)
            .checked_mul(pair_size)
            .ok_or(Error::InvalidLayout)?;
        self.ensure_valid(map.data, byte_len)?;

        let mut mouse_x = None;
        let mut mouse_y = None;
        for index in 0..map.len as u64 {
            let pair = checked_add(
                map.data,
                index
                    .checked_mul(pair_size as u64)
                    .ok_or(Error::InvalidLayout)?,
            )?;
            let key = self.read_value::<Key>(pair)?;
            if key.name == 0 || key.details == 0 {
                continue;
            }

            let details = self.read_value::<KeyDetails>(key.details)?;
            let name = match self.display_name(details.long_display_name) {
                Ok(name) => name,
                Err(Error::InvalidAddress(_)) => continue,
                Err(error) => return Err(error),
            };
            let state = checked_add(pair, size_of::<Key>() as u64)?;

            if contains_utf16(&name, "Mouse X") {
                mouse_x = Some(state);
            } else if contains_utf16(&name, "Mouse Y") {
                mouse_y = Some(state);
            }
            if mouse_x.is_some() && mouse_y.is_some() {
                break;
            }
        }

        Ok(AxisCache {
            player_input,
            mouse_x: mouse_x.ok_or(Error::MouseAxesNotFound)?,
            mouse_y: mouse_y.ok_or(Error::MouseAxesNotFound)?,
        })
    }

    fn display_name(&self, text: u64) -> Result<[u16; 32], Error<M::Error>> {
        self.ensure_valid(text, 0x28)?;
        let data = self.read_value::<u64>(checked_add(text, 0x20)?)?;
        self.ensure_valid(data, size_of::<[u16; 32]>())?;
        self.read_value(data)
    }

    fn update_axis(&self, address: u64, delta: i32) -> Result<(), Error<M::Error>> {
        let state = self.read_value::<KeyState>(address)?;
        let mut maximum = 0u32;

        for events in state
            .event_counts
            .iter()
            .chain(state.event_accumulators.iter())
        {
            if events.len == 0 || events.data == 0 {
                continue;
            }
            let last = checked_add(
                events.data,
                u64::from(events.len - 1) * size_of::<u32>() as u64,
            )?;
            maximum = maximum.max(self.read_value::<u32>(last)?);
        }

        let slot = usize::from(state.value.x != 0.0) * 2;
        let mut accumulator = state.raw_value_accumulator;
        accumulator.x += delta as f32;
        self.write_value(
            checked_add(address, offset_of!(KeyState, raw_value_accumulator) as u64)?,
            &accumulator,
        )?;
        self.write_value(
            checked_add(address, offset_of!(KeyState, sample_count) as u64)?,
            &state.sample_count.saturating_add(1),
        )?;

        let events = state.event_accumulators[slot];
        if events.data != 0 && events.len < events.capacity {
            let next = checked_add(events.data, u64::from(events.len) * size_of::<u32>() as u64)?;
            self.write_value(next, &maximum.saturating_add(1))?;
            let len_address = checked_add(
                address,
                (offset_of!(KeyState, event_accumulators)
                    + slot * size_of::<ArrayHeader>()
                    + offset_of!(ArrayHeader, len)) as u64,
            )?;
            self.write_value(len_address, &(events.len + 1))?;
        }

        Ok(())
    }

    fn ensure_valid(&self, address: u64, len: usize) -> Result<(), Error<M::Error>> {
        if address != 0 && self.memory.is_valid(address, len) {
            Ok(())
        } else {
            Err(Error::InvalidAddress(address))
        }
    }

    fn read_value<T: Pod + Zeroable>(&self, address: u64) -> Result<T, Error<M::Error>> {
        self.ensure_valid(address, size_of::<T>())?;
        let mut value = T::zeroed();
        self.memory
            .read(address, bytes_of_mut(&mut value))
            .map_err(Error::Memory)?;
        Ok(value)
    }

    fn write_value<T: Pod>(&self, address: u64, value: &T) -> Result<(), Error<M::Error>> {
        self.ensure_valid(address, size_of::<T>())?;
        self.memory
            .write(address, bytes_of(value))
            .map_err(Error::Memory)
    }
}

fn checked_add<E>(base: u64, offset: u64) -> Result<u64, Error<E>> {
    base.checked_add(offset).ok_or(Error::InvalidLayout)
}

fn scaled_delta(delta: i32, scale: f32) -> i32 {
    if scale.is_finite() {
        (delta as f32 * scale).round() as i32
    } else {
        0
    }
}

fn contains_utf16(haystack: &[u16], needle: &str) -> bool {
    let needle: Vec<u16> = needle.encode_utf16().collect();
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}
