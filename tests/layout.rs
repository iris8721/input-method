use input_method::{ArrayHeader, Key, KeyDetails, KeyState};
use std::mem::{offset_of, size_of};

#[test]
fn layouts_match_the_target_abi() {
    assert_eq!(size_of::<ArrayHeader>(), 0x10);
    assert_eq!(size_of::<Key>(), 0x18);
    assert_eq!(size_of::<KeyState>(), 0xd0);
    assert_eq!(size_of::<KeyDetails>(), 0x90);
    assert_eq!(offset_of!(KeyDetails, long_display_name), 0x60);
    assert_eq!(offset_of!(KeyState, event_accumulators), 0x70);
    assert_eq!(offset_of!(KeyState, raw_value_accumulator), 0xc0);
}
