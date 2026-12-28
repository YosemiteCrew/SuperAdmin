use superadmin::deadlines::{
    compute_due_at_ms, latest_received_day, partition_data_requests, time_clip, utc_label,
};

const DAY: f64 = 86_400_000.0;
const LIMIT: f64 = 100_000_000.0 * DAY;

#[test]
fn the_register_compares_whole_milliseconds_within_the_calendar_range() {
    for value in [-LIMIT, -1.99, -0.5, 0.0, 0.999, 9.75, LIMIT] {
        assert_eq!(time_clip(value), Some(value.trunc() as i64));
    }
    for value in [
        -LIMIT - 1.0,
        LIMIT + 1.0,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NAN,
    ] {
        assert_eq!(time_clip(value), None);
    }
}

#[test]
fn invalid_dates_stay_invalid() {
    for ms in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        LIMIT + 1.0,
        -LIMIT - 1.0,
    ] {
        assert!(compute_due_at_ms(ms, 1.0).is_nan());
    }
}

#[test]
fn time_clip_at_both_limits() {
    assert_eq!(compute_due_at_ms(LIMIT, -1.0), LIMIT - 31.0 * DAY);
    assert_eq!(compute_due_at_ms(-LIMIT + 30.0 * DAY, -1.0), -LIMIT);
    assert!(compute_due_at_ms(-LIMIT + 30.0 * DAY - 1.0, -1.0).is_nan());
    assert!(compute_due_at_ms(-LIMIT, -1.0).is_nan());
    assert_eq!(compute_due_at_ms(-LIMIT, 1.0), -LIMIT + 30.0 * DAY);
    assert_eq!(compute_due_at_ms(LIMIT - 31.0 * DAY, 1.0), LIMIT);
    assert!(compute_due_at_ms(LIMIT - 31.0 * DAY + 1.0, 1.0).is_nan());
    assert!(compute_due_at_ms(LIMIT, 1.0).is_nan());
}

#[test]
fn leap_centuries_and_short_months() {
    for (start, end) in [
        (-2_206_396_800_000.0, -2_203_977_600_000.0), // January 31, 1900
        (1_706_659_200_000.0, 1_709_164_800_000.0),   // January 31, 2024
        (949_276_800_000.0, 951_782_400_000.0),       // January 31, 2000
        (1_711_843_200_000.0, 1_714_435_200_000.0),   // March 31, 2024
    ] {
        let time = 45_296_789.0;
        assert_eq!(compute_due_at_ms(start + time, 1.0), end + time);
    }
}

#[test]
fn astronomical_years_and_rollover() {
    for (start, end) in [
        (-62_167_305_600_000.0, -62_164_627_200_000.0), // -1 to 0
        (-62_164_627_200_000.0, -62_162_121_600_000.0), // leap year 0
        (-59_011_545_600_000.0, -59_008_867_200_000.0), // 99 to 100
    ] {
        assert_eq!(compute_due_at_ms(start, 1.0), end);
    }
}

#[test]
fn pre_epoch_and_fractional_milliseconds() {
    assert_eq!(compute_due_at_ms(-1.9, 1.0), 31.0 * DAY - 1.0);
    assert_eq!(compute_due_at_ms(0.9, 2.0), 59.0 * DAY);
}

#[test]
fn year_boundaries_and_month_offsets() {
    // January 1, 1971 and December 31, 2072 straddle opposite rounding boundaries.
    assert_eq!(compute_due_at_ms(31_536_000_000.0, 1.0), 34_214_400_000.0);
    assert_eq!(
        compute_due_at_ms(3_250_368_000_000.0, 2.0),
        3_255_465_600_000.0
    );
    assert_eq!(compute_due_at_ms(0.0, -1.0), -31.0 * DAY);
    assert_eq!(compute_due_at_ms(0.0, -12.0), -365.0 * DAY);
    assert_eq!(compute_due_at_ms(31.0 * DAY, -1.5), 0.0);
    for months in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        -4_000_000.0,
        4_000_000.0,
    ] {
        assert!(compute_due_at_ms(0.0, months).is_nan());
    }
}

#[test]
fn stable_order_including_unknown_statuses() {
    let rows = [
        "fulfilled",
        "in_progress",
        "Received",
        "received",
        "rejected",
        "received",
        "other",
    ];
    let original = rows;
    let order = partition_data_requests(rows.len() as u32, |i| {
        Ok::<_, ()>((i, Some(rows[i as usize].to_owned())))
    })
    .unwrap();
    assert_eq!(order, [1, 3, 5, 0, 2, 4, 6]);
    assert_eq!(rows, original);
}

#[test]
fn reads_each_pass_independently() {
    let mut reads = vec![];
    let order = partition_data_requests(2, |i| {
        reads.push(i);
        Ok::<_, ()>((
            i,
            (reads.len() == 1 || reads.len() == 4).then(|| "received".to_owned()),
        ))
    })
    .unwrap();
    assert_eq!(reads, [0, 1, 0, 1]);
    assert_eq!(order, [0, 0]);
}

#[test]
fn the_register_omits_seconds_but_the_trail_keeps_them() {
    for (time, short, precise) in [
        (0.0, "Jan 1, 1970, 12:00 AM", "Jan 1, 1970, 12:00:00 AM"),
        (
            43_200_000.0,
            "Jan 1, 1970, 12:00 PM",
            "Jan 1, 1970, 12:00:00 PM",
        ),
        (
            47_117_999.0,
            "Jan 1, 1970, 1:05 PM",
            "Jan 1, 1970, 1:05:17 PM",
        ),
        (-1.9, "Dec 31, 1969, 11:59 PM", "Dec 31, 1969, 11:59:59 PM"),
        (-0.9, "Jan 1, 1970, 12:00 AM", "Jan 1, 1970, 12:00:00 AM"),
        (
            1_709_164_800_000.0,
            "Feb 29, 2024, 12:00 AM",
            "Feb 29, 2024, 12:00:00 AM",
        ),
    ] {
        assert_eq!(utc_label(time, false), short);
        assert_eq!(utc_label(time, true), precise);
    }
}

#[test]
fn display_years_are_not_padded_and_dates_outside_the_range_are_invalid() {
    for (time, expected) in [
        (-LIMIT, "Apr 20, 271822, 12:00 AM"),
        (-62_198_755_200_000.0, "Jan 1, 2, 12:00 AM"),
        (-62_167_219_200_000.0, "Jan 1, 1, 12:00 AM"),
        (LIMIT, "Sep 13, 275760, 12:00 AM"),
    ] {
        assert_eq!(utc_label(time, false), expected);
    }
    for time in [
        -LIMIT - 1.0,
        LIMIT + 1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(utc_label(time, true), "Invalid Date");
    }
}

#[test]
fn the_latest_received_date_advances_one_utc_day_before_truncation() {
    for (time, date) in [
        (-DAY - 1.0, "1969-12-31"),
        (-DAY - 0.9, "1970-01-01"),
        (0.0, "1970-01-02"),
        (DAY - 1.0, "1970-01-02"),
        (1_709_164_800_000.0 - DAY, "2024-02-29"),
        (1_709_164_800_000.0, "2024-03-01"),
        (-62_167_219_200_000.0 - DAY, "0000-01-01"),
        (-62_167_219_200_000.0 - DAY - 1.0, "-000001-12"),
        (253_402_300_800_000.0 - DAY - 1.0, "9999-12-31"),
        (253_402_300_800_000.0 - DAY, "+010000-01"),
        (-LIMIT - DAY, "-271821-04"),
        (LIMIT - DAY, "+275760-09"),
    ] {
        assert_eq!(latest_received_day(time).as_deref(), Some(date));
    }
}

#[test]
fn the_received_date_limit_rejects_an_invalid_next_day() {
    for time in [
        -LIMIT - DAY - 1.0,
        LIMIT - DAY + 1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ] {
        assert_eq!(latest_received_day(time), None);
    }
}
