use super::{
    find::Timestamps,
    patch::{PATCH, RelativeBucket, bucket_floor, next_threshold_floor, ready},
    settings::Settings,
};

const YEAR_SECS: f64 = 31_556_952.0;
const MONTH_SECS: f64 = 2_629_746.0;

fn bucket(unit: u64, plural: u64, count: f64) -> RelativeBucket {
    RelativeBucket {
        unit,
        plural,
        count,
    }
}

#[test]
fn defaults_are_disabled() {
    let settings = Settings::default();
    assert!(!settings.enabled);
    let decoded: Settings = serde_json::from_str("{}").unwrap();
    assert!(!decoded.enabled);
}

#[test]
fn rounds_years_and_minutes_down() {
    assert_eq!(bucket_floor(7.6 * YEAR_SECS, 0), bucket(5, 1, 7.0));
    assert_eq!(bucket_floor(1.9 * YEAR_SECS, 0), bucket(5, 0, 0.0));
    assert_eq!(bucket_floor(1.9 * 60.0, 0), bucket(1, 0, 0.0));
    assert_eq!(bucket_floor(2.9 * 60.0, 0), bucket(1, 1, 2.0));
}

#[test]
fn respects_standard_mode_thresholds() {
    assert_eq!(bucket_floor(0.0, 0), bucket(0, 0, 0.0));
    assert_eq!(bucket_floor(44.0, 0), bucket(0, 0, 0.0));
    assert_eq!(bucket_floor(44.9, 0), bucket(0, 0, 0.0));
    assert_eq!(bucket_floor(45.0, 0), bucket(1, 0, 0.0));
    assert_eq!(bucket_floor(44.9 * 60.0, 0), bucket(1, 1, 44.0));
    assert_eq!(bucket_floor(45.0 * 60.0, 0), bucket(2, 0, 0.0));
    assert_eq!(bucket_floor(21.9 * 3600.0, 0), bucket(2, 1, 21.0));
    assert_eq!(bucket_floor(22.0 * 3600.0, 0), bucket(3, 0, 0.0));
    assert_eq!(bucket_floor(25.9 * 86400.0, 0), bucket(3, 1, 25.0));
    assert_eq!(bucket_floor(26.0 * 86400.0, 0), bucket(4, 0, 0.0));
    assert_eq!(bucket_floor(10.9 * MONTH_SECS, 0), bucket(4, 1, 10.0));
    assert_eq!(bucket_floor(11.0 * MONTH_SECS, 0), bucket(5, 0, 0.0));
}

#[test]
fn respects_compact_mode_thresholds() {
    assert_eq!(bucket_floor(0.0, 1), bucket(0, 1, 0.0));
    assert_eq!(bucket_floor(44.0, 1), bucket(0, 1, 44.0));
    assert_eq!(bucket_floor(59.9, 1), bucket(0, 1, 59.0));
    assert_eq!(bucket_floor(60.0, 1), bucket(1, 0, 0.0));
    assert_eq!(bucket_floor(59.9 * 60.0, 1), bucket(1, 1, 59.0));
    assert_eq!(bucket_floor(60.0 * 60.0, 1), bucket(2, 0, 0.0));
}

#[test]
fn next_threshold_is_strictly_increasing_and_saturates() {
    let samples = [
        0,
        10,
        44,
        45,
        60,
        119,
        120,
        179,
        3600,
        7199,
        86400,
        2_629_746,
        31_556_952,
        7 * 31_556_952,
    ];
    for mode in [0, 1] {
        for elapsed in samples {
            let next = next_threshold_floor(elapsed, mode);
            assert!(next > elapsed, "mode={mode} elapsed={elapsed} next={next}");
        }
        assert_eq!(next_threshold_floor(u64::MAX, mode), u64::MAX);
    }
    assert_eq!(next_threshold_floor(0, 0), 45);
    assert_eq!(next_threshold_floor(44, 0), 45);
    assert_eq!(next_threshold_floor(45, 0), 120);
    assert_eq!(next_threshold_floor(119, 0), 120);
    assert_eq!(next_threshold_floor(120, 0), 180);
    assert_eq!(next_threshold_floor(0, 1), 1);
    assert_eq!(next_threshold_floor(59, 1), 60);
    assert_eq!(next_threshold_floor(60, 1), 120);
}

#[test]
fn layout_metadata_and_serde() {
    assert_eq!(std::mem::size_of::<RelativeBucket>(), 24);
    assert_eq!(PATCH.name, "Relative timestamp rounding");
    assert_eq!(PATCH.replacement.len(), 2);
    assert!(!ready());
    let expected = Timestamps {
        bucket: 0x1000,
        next_threshold: 0x2000,
    };
    let json = serde_json::to_string(&expected).unwrap();
    let decoded: Timestamps = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, expected);
}
