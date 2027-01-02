//! Replaces relative timestamp rounding with floor bucketing and matching thresholds.
use super::{
    find::{Timestamps, find},
    settings::SETTINGS,
};
use crate::engine::patch::{Argument, Patch, function};
use std::sync::OnceLock;

/// Result layout returned by the relative timestamp bucketing helper.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RelativeBucket {
    pub unit: u64,
    pub plural: u64,
    pub count: f64,
}

/// Transparent wrapper so `f64` is classified as a floating-point register argument.
#[repr(transparent)]
#[derive(Clone, Copy)]
struct F64(f64);

impl Argument for F64 {
    const FLOAT: bool = true;
}

/// `bucket(out, abs_secs, mode) -> out`.
type BucketFn = unsafe extern "C" fn(*mut RelativeBucket, F64, u32) -> *mut RelativeBucket;
/// `next_threshold(elapsed_secs, mode) -> u64`.
type NextThresholdFn = unsafe extern "C" fn(u64, u32) -> u64;

static BUCKET: OnceLock<BucketFn> = OnceLock::new();
static NEXT_THRESHOLD: OnceLock<NextThresholdFn> = OnceLock::new();

pub fn ready() -> bool {
    BUCKET.get().is_some() && NEXT_THRESHOLD.get().is_some()
}

pub(crate) static PATCH: Patch<Timestamps> = Patch {
    name: "Relative timestamp rounding",
    find: |discord| find(discord.index),
    replacement: &[
        function(|found| found.bucket, &BUCKET, bucket_detour),
        function(
            |found| found.next_threshold,
            &NEXT_THRESHOLD,
            next_threshold_detour,
        ),
    ],
    ..Patch::BASE
};

/// Chooses the relative timestamp unit and count by flooring each unit.
pub(super) fn bucket_floor(abs_secs: f64, mode: u32) -> RelativeBucket {
    let s = abs_secs.floor();
    let m = (abs_secs / 60.0).floor();
    let h = (abs_secs / 3600.0).floor();
    let d = (abs_secs / 86400.0).floor();
    let months_f = (abs_secs / 86400.0) * 4800.0 / 146097.0;
    let mo = months_f.floor();
    let y = (months_f / 12.0).floor();
    let (ss, s_max) = if mode == 0 {
        (44.0, 45.0)
    } else {
        (-1.0, 60.0)
    };

    let (unit, plural, count) = if s <= ss {
        (0, 0, 0.0)
    } else if s < s_max {
        (0, 1, s)
    } else if m <= 1.0 {
        (1, 0, 0.0)
    } else if m < s_max {
        (1, 1, m)
    } else if h <= 1.0 {
        (2, 0, 0.0)
    } else if h < 22.0 {
        (2, 1, h)
    } else if d <= 1.0 {
        (3, 0, 0.0)
    } else if d < 26.0 {
        (3, 1, d)
    } else if mo <= 1.0 {
        (4, 0, 0.0)
    } else if mo < 11.0 {
        (4, 1, mo)
    } else if y <= 1.0 {
        (5, 0, 0.0)
    } else {
        (5, 1, y)
    };
    RelativeBucket {
        unit,
        plural,
        count,
    }
}

/// Computes the next elapsed second at which `bucket_floor` can advance.
pub(super) fn next_threshold_floor(elapsed_secs: u64, mode: u32) -> u64 {
    const UNIT_SECS: [f64; 6] = [1.0, 60.0, 3600.0, 86400.0, 2_629_746.0, 31_556_952.0];
    let bucket = bucket_floor(elapsed_secs as f64, mode);
    let unit_secs = UNIT_SECS[bucket.unit.min(5) as usize];
    let next = if bucket.plural != 0 {
        ((elapsed_secs as f64 / unit_secs).floor() + 1.0) * unit_secs
    } else if bucket.unit != 0 {
        2.0 * unit_secs
    } else {
        45.0
    };
    (next.ceil() as u64).max(elapsed_secs.saturating_add(1))
}

unsafe extern "C" fn bucket_detour(
    out: *mut RelativeBucket,
    abs_secs: F64,
    mode: u32,
) -> *mut RelativeBucket {
    if !out.is_null() && enabled() {
        // SAFETY: caller provides writable storage for the returned bucket.
        unsafe { out.write(bucket_floor(abs_secs.0, mode)) };
        return out;
    }
    unsafe { BUCKET.wait()(out, abs_secs, mode) }
}

unsafe extern "C" fn next_threshold_detour(elapsed_secs: u64, mode: u32) -> u64 {
    if enabled() {
        return next_threshold_floor(elapsed_secs, mode);
    }
    unsafe { NEXT_THRESHOLD.wait()(elapsed_secs, mode) }
}

fn enabled() -> bool {
    std::panic::catch_unwind(|| SETTINGS.get().enabled).unwrap_or(false)
}
