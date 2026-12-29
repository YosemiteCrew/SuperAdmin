use superadmin::requestaddress::{Address, select};

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

#[test]
fn nearest_nonempty_hop_stops_the_reads() {
    for (s, expected) in [
        ("a", 0..1),
        ("a, b, c , ,", 6..7),
        (",, ☀, 🚲 ,\t,", 6..8),
        ("a, b c, ", 3..6),
    ] {
        let mut reads = vec![];
        let result = select(|name| {
            reads.push(name);
            Ok::<_, ()>(Some((name, units(s))))
        });
        assert_eq!(reads, ["x-forwarded-for"]);
        assert_eq!(result, Ok(Address::Selected("x-forwarded-for", expected)));
    }
}

#[test]
fn trim_matches_js_without_converting_surrogates() {
    let raw = vec![0xfeff, 0x3000, 0xd800, 0x85, 0xdc00, 0x2029, 0xfeff];
    assert_eq!(
        select(|_| Ok::<_, ()>(Some(((), raw.clone())))),
        Ok(Address::Selected((), 2..5))
    );
    assert_eq!(
        select(|_| Ok::<_, ()>(Some(((), vec![0x85])))),
        Ok(Address::Selected((), 0..1))
    );
}

#[test]
fn fallback_is_one_opaque_value_or_the_shared_bucket() {
    for first in [None, Some(""), Some(" , ,\t,")] {
        for last in [None, Some(""), Some("\u{feff} "), Some(" x,y ")] {
            let mut reads = vec![];
            let result = select(|name| {
                reads.push(name);
                let value = if reads.len() == 1 { first } else { last };
                Ok::<_, ()>(value.map(|s| (name, units(s))))
            });
            assert_eq!(reads, ["x-forwarded-for", "x-real-ip"]);
            let expected = if last == Some(" x,y ") {
                Address::Selected("x-real-ip", 1..4)
            } else {
                Address::Shared("unknown")
            };
            assert_eq!(result, Ok(expected));
        }
    }
}

#[test]
fn failed_reads_stop_immediately() {
    for fail in 1..=2 {
        let mut calls = 0;
        let result = select::<(), _>(|_| {
            calls += 1;
            if calls == fail { Err(calls) } else { Ok(None) }
        });
        assert_eq!(result, Err(fail));
        assert_eq!(calls, fail);
    }
}
