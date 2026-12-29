use superadmin::avatars::{admin_initials, tone, user_initials};

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

#[test]
fn palette_counts_code_points_and_lone_units() {
    assert_eq!(tone(&[]), 0);
    assert_eq!(tone(&units("a")), 1);
    assert_eq!(tone(&units("b")), 2);
    assert_eq!(tone(&units("😀")), (0x1f600 % 3) as u8);
    assert_eq!(
        tone(&[0xd802, 65, 0xdc01]),
        ((0xd802 + 65 + 0xdc01) % 3) as u8
    );
    assert_eq!(tone(&[0xffff; 4096]), 0);
}

#[test]
fn users_take_first_two_nonempty_local_parts() {
    assert_eq!(user_initials(&units("._ß.-_é.z@a.b")), units("ßé"));
    for separator in ['.', '-', '_'] {
        assert_eq!(
            user_initials(&units(&format!("ab{separator}cd"))),
            units("ac")
        );
    }
    assert_eq!(user_initials(&[0xd801, 46, 0xdc28]), [0xd801, 0xdc28]);
    assert_eq!(user_initials(&units("😀.x")), [0xd83d, 120]);
}

#[test]
fn users_slice_the_original_local_part_or_use_a_dash() {
    for (input, expected) in [
        ("", "—"),
        ("@domain", "—"),
        ("x@a.b", "x"),
        ("-abc", "-a"),
        ("..", ".."),
        ("😀", "😀"),
        ("ab@x.y", "ab"),
    ] {
        assert_eq!(user_initials(&units(input)), units(expected));
    }
    assert_eq!(user_initials(&units("x😀")), [120, 0xd83d]);
}

#[test]
fn administrators_count_empty_fields_before_skipping_them() {
    for (name, expected) in [
        ("\u{feff} a\tb ", "ab"),
        ("a  b", "a"),
        ("@b", "b"),
        ("a@@b", "a"),
        ("a\u{85}b", "a"),
        ("a\u{2028}b", "ab"),
        ("ß é", "ßé"),
    ] {
        assert_eq!(admin_initials(&units(name), &[]), units(expected));
    }
    assert_eq!(admin_initials(&[0xd801, 32, 0xdc28], &[]), [0xd801, 0xdc28]);
}

#[test]
fn administrators_use_the_untrimmed_email_only_for_blank_names() {
    for (email, expected) in [("", "?"), ("  ab", "?"), (" a@b", "a"), ("ab@cd", "ac")] {
        assert_eq!(
            admin_initials(&units(" \u{feff}"), &units(email)),
            units(expected)
        );
    }
    assert_eq!(admin_initials(&units("@@"), &units("ab@cd")), units("?"));
}

#[test]
fn palette_stays_stable_when_the_sum_exceeds_a_32_bit_counter() {
    let seed = [0xdbff, 0xdfff].repeat(4096);
    let sum = u64::from(char::MAX as u32) * 4096;
    assert!(sum > u64::from(u32::MAX));
    assert_eq!(u64::from(tone(&seed)), sum % 3);
}
