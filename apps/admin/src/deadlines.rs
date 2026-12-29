const DAY: i64 = 86_400_000;
const LIMIT: i64 = 100_000_000 * DAY;
const FIRST_YEAR: i64 = -271_821;
const LAST_YEAR: i64 = 275_760;

// Days since 1970-01-01. Euclidean division counts leap days before year zero too.
fn january_first(year: i64) -> i64 {
    let y = year - 1;
    365 * y + y.div_euclid(4) - y.div_euclid(100) + y.div_euclid(400) - 719_162
}

fn month_length(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn calendar_date(ms: i64) -> (i64, i64, i64) {
    let day = ms.div_euclid(DAY);
    // A Gregorian cycle has 146097 days. The mean year length places
    // January 1 within a few days of its true date, even before the epoch.
    let estimate = 1970 + (day * 400).div_euclid(146_097);
    let year = (estimate - 1..=estimate + 1)
        .rfind(|&y| january_first(y) <= day)
        .expect("Gregorian year within one year of estimate");
    let mut offset = day - january_first(year);
    let mut month = 1;
    for next in 2..=12 {
        let length = month_length(year, month);
        if offset < length {
            break;
        }
        offset -= length;
        month = next;
    }
    (year, month, offset + 1)
}

pub fn time_clip(timestamp: f64) -> Option<i64> {
    (-(LIMIT as f64)..=LIMIT as f64)
        .contains(&timestamp)
        .then_some(timestamp as i64)
}

pub fn epoch_millis(time: std::time::SystemTime) -> Option<i64> {
    let ms = match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(span) => i64::try_from(span.as_millis()).ok()?,
        Err(before) => -i64::try_from(before.duration().as_nanos().div_ceil(1_000_000)).ok()?,
    };
    (-LIMIT..=LIMIT).contains(&ms).then_some(ms)
}

pub fn iso_timestamp(ms: i64) -> Option<String> {
    if !(-LIMIT..=LIMIT).contains(&ms) {
        return None;
    }
    let (year, month, day) = calendar_date(ms);
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else {
        format!("{year:+07}")
    };
    let time = ms.rem_euclid(DAY);
    let hours = time / 3_600_000;
    let minutes = time / 60_000 % 60;
    let seconds = time / 1000 % 60;
    let millis = time % 1000;
    Some(format!(
        "{year}-{month:02}-{day:02}T{hours:02}:{minutes:02}:{seconds:02}.{millis:03}Z"
    ))
}

pub fn utc_label(timestamp: f64, seconds: bool) -> String {
    if !(-(LIMIT as f64)..=LIMIT as f64).contains(&timestamp) {
        return "Invalid Date".into();
    }
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let ms = timestamp as i64;
    let (year, month, day) = calendar_date(ms);
    let year = if year > 0 { year } else { 1 - year };
    let label = MONTHS[(month - 1) as usize];
    let time = ms.rem_euclid(DAY) / 1000;
    let period = if time < 43_200 { "AM" } else { "PM" };
    let hour = (time / 3600 + 11) % 12 + 1;
    let minute = time / 60 % 60;
    if seconds {
        let second = time % 60;
        format!("{label} {day}, {year}, {hour}:{minute:02}:{second:02} {period}")
    } else {
        format!("{label} {day}, {year}, {hour}:{minute:02} {period}")
    }
}

pub fn latest_received_day(now_ms: f64) -> Option<String> {
    let next = now_ms + DAY as f64;
    if !(-(LIMIT as f64)..=LIMIT as f64).contains(&next) {
        return None;
    }
    let (year, month, day) = calendar_date(next as i64);
    // The form uses the first ten characters of the ISO date, even for expanded years.
    Some(if (0..=9999).contains(&year) {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        format!("{year:+07}-{month:02}")
    })
}

pub fn compute_due_at_ms(received_at: f64, months: f64) -> f64 {
    if received_at.abs() > LIMIT as f64 || !received_at.is_finite() {
        return f64::NAN;
    }
    let ms = received_at as i64;
    let (year, month, day) = calendar_date(ms);
    let offset = day - 1;
    let target = ((month - 1) as f64 + months).trunc();
    let target_year = year as f64 + (target / 12.0).floor();
    if !(FIRST_YEAR as f64..=LAST_YEAR as f64).contains(&target_year) {
        return f64::NAN;
    }
    let year = target_year as i64;
    let month = (target as i64).rem_euclid(12) + 1;
    let first = january_first(year) + (1..month).map(|m| month_length(year, m)).sum::<i64>();
    // setUTCMonth clips the rolled date before setUTCDate can clamp overflow.
    let rolled = (first + offset) * DAY + ms.rem_euclid(DAY);
    if rolled.abs() > LIMIT {
        return f64::NAN;
    }
    let overflow = (offset + 1 - month_length(year, month)).max(0);
    (rolled - overflow * DAY) as f64
}

pub fn partition_data_requests<T, E>(
    len: u32,
    mut read: impl FnMut(u32) -> Result<(T, Option<String>), E>,
) -> Result<Vec<T>, E> {
    let mut result = Vec::new();
    for open in [true, false] {
        for index in 0..len {
            let (row, status) = read(index)?;
            if matches!(status.as_deref(), Some("received" | "in_progress")) == open {
                result.push(row);
            }
        }
    }
    Ok(result)
}
