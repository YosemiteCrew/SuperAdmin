use std::time::{Duration, SystemTime, UNIX_EPOCH};
pub(super) use superadmin::deadlines::epoch_millis as milliseconds;

const DATE_LIMIT: i64 = 8_640_000_000_000_000;

pub(super) fn timestamp(millis: i64) -> Option<SystemTime> {
    if !(-DATE_LIMIT..=DATE_LIMIT).contains(&millis) {
        return None;
    }
    let distance = Duration::from_millis(millis.unsigned_abs());
    if millis.is_negative() {
        UNIX_EPOCH.checked_sub(distance)
    } else {
        UNIX_EPOCH.checked_add(distance)
    }
}

pub(super) fn now() -> Option<i64> {
    milliseconds(SystemTime::now())
}

pub(super) fn current_timestamp() -> Option<SystemTime> {
    now().and_then(timestamp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_keep_millisecond_precision_on_either_side_of_the_epoch() {
        for millis in [
            -DATE_LIMIT,
            -1_001,
            -1,
            0,
            1,
            1_001,
            1_778_345_981_999,
            DATE_LIMIT,
        ] {
            let time = timestamp(millis).unwrap();
            assert_eq!(milliseconds(time), Some(millis));
        }
        assert_eq!(timestamp(-1), Some(UNIX_EPOCH - Duration::from_millis(1)));
    }

    #[test]
    fn fractional_readings_use_the_start_of_the_containing_millisecond() {
        let tick = Duration::from_nanos(1);
        assert_eq!(milliseconds(UNIX_EPOCH - tick), Some(-1));
        assert_eq!(milliseconds(UNIX_EPOCH + tick), Some(0));
        assert_eq!(
            milliseconds(UNIX_EPOCH - Duration::from_millis(1) - tick),
            Some(-2)
        );
    }

    #[test]
    fn a_stored_instant_is_a_current_whole_millisecond() {
        let start = milliseconds(SystemTime::now()).unwrap();
        let instant = current_timestamp().unwrap();
        let finish = milliseconds(SystemTime::now()).unwrap();
        let ms = milliseconds(instant).unwrap();
        assert!((start..=finish).contains(&ms));
        assert_eq!(timestamp(ms), Some(instant));
    }

    #[test]
    fn invalid_send_times_are_rejected_in_both_directions() {
        for millis in [i64::MIN, -DATE_LIMIT - 1, DATE_LIMIT + 1, i64::MAX] {
            assert!(timestamp(millis).is_none());
        }
        let delta = Duration::from_millis((DATE_LIMIT + 1).unsigned_abs());
        assert_eq!(milliseconds(UNIX_EPOCH + delta), None);
        assert_eq!(milliseconds(UNIX_EPOCH - delta), None);
    }
}
