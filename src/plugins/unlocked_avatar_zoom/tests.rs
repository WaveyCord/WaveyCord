use super::{
    patch::{ImageCropState, apply_zoom},
    settings::{DEFAULT_ZOOM, MAX_ZOOM, MIN_ZOOM, Settings, clamp_multiplier},
};
use std::mem::offset_of;

fn sample_state(img_w: f32, img_h: f32, crop_w: f32, crop_h: f32) -> ImageCropState {
    ImageCropState {
        _head: [0; 8],
        img_w,
        img_h,
        crop_w,
        crop_h,
        max_y: 0.0,
        min_y: 0.0,
        min_x: 0.0,
        max_x: 0.0,
        x: 0.0,
        y: 0.0,
        zoom: 1.0,
    }
}

#[test]
fn settings_defaults_and_clamping() {
    let settings = Settings::default();
    assert!(!settings.enabled);
    assert_eq!(settings.zoom_multiplier, DEFAULT_ZOOM);
    assert_eq!(clamp_multiplier(0), MIN_ZOOM);
    assert_eq!(clamp_multiplier(1), MIN_ZOOM);
    assert_eq!(clamp_multiplier(4), 4);
    assert_eq!(clamp_multiplier(16), MAX_ZOOM);
    assert_eq!(clamp_multiplier(99), MAX_ZOOM);
}

#[test]
fn crop_state_field_offsets_match_layout() {
    assert_eq!(offset_of!(ImageCropState, img_w), 0x08);
    assert_eq!(offset_of!(ImageCropState, img_h), 0x0c);
    assert_eq!(offset_of!(ImageCropState, crop_w), 0x10);
    assert_eq!(offset_of!(ImageCropState, crop_h), 0x14);
    assert_eq!(offset_of!(ImageCropState, max_y), 0x18);
    assert_eq!(offset_of!(ImageCropState, min_y), 0x1c);
    assert_eq!(offset_of!(ImageCropState, min_x), 0x20);
    assert_eq!(offset_of!(ImageCropState, max_x), 0x24);
    assert_eq!(offset_of!(ImageCropState, x), 0x28);
    assert_eq!(offset_of!(ImageCropState, y), 0x2c);
    assert_eq!(offset_of!(ImageCropState, zoom), 0x30);
}

#[test]
fn applies_zoom_and_pan_bounds_at_1x_4x_and_16x() {
    let mut state = sample_state(200.0, 100.0, 100.0, 100.0);

    apply_zoom(&mut state, 1.0, 4.0);
    assert_eq!(state.zoom, 1.0);
    assert_eq!((state.min_x, state.max_x), (-50.0, 50.0));
    assert_eq!((state.min_y, state.max_y), (0.0, 0.0));

    apply_zoom(&mut state, 4.0, 4.0);
    assert_eq!(state.zoom, 4.0);
    assert_eq!((state.min_x, state.max_x), (-350.0, 350.0));
    assert_eq!((state.min_y, state.max_y), (-150.0, 150.0));

    apply_zoom(&mut state, 16.0, 16.0);
    assert_eq!(state.zoom, 16.0);
    assert_eq!((state.min_x, state.max_x), (-1550.0, 1550.0));
    assert_eq!((state.min_y, state.max_y), (-750.0, 750.0));
}

#[test]
fn clamps_zoom_pan_position_and_handles_invalid_inputs() {
    let mut state = sample_state(100.0, 100.0, 100.0, 100.0);
    state.x = 500.0;
    state.y = -500.0;

    apply_zoom(&mut state, 10.0, 4.0);
    assert_eq!(state.zoom, 4.0);
    assert_eq!((state.min_x, state.max_x), (-150.0, 150.0));
    assert_eq!((state.min_y, state.max_y), (-150.0, 150.0));
    assert_eq!(state.x, 150.0);
    assert_eq!(state.y, -150.0);

    apply_zoom(&mut state, 0.5, 4.0);
    assert_eq!(state.zoom, 1.0);
    assert_eq!((state.min_x, state.max_x), (0.0, 0.0));
    assert_eq!((state.min_y, state.max_y), (0.0, 0.0));
    assert_eq!((state.x, state.y), (0.0, 0.0));

    state.x = f32::NAN;
    state.y = f32::INFINITY;
    apply_zoom(&mut state, f32::NAN, 4.0);
    assert_eq!(state.zoom, 1.0);
    assert_eq!((state.x, state.y), (0.0, 0.0));

    let mut undersized = sample_state(50.0, 50.0, 100.0, 100.0);
    undersized.x = 20.0;
    undersized.y = -20.0;
    apply_zoom(&mut undersized, 1.0, 4.0);
    assert_eq!((undersized.min_x, undersized.max_x), (0.0, 0.0));
    assert_eq!((undersized.min_y, undersized.max_y), (0.0, 0.0));
    assert_eq!((undersized.x, undersized.y), (0.0, 0.0));
}
