use std::rc::Rc;
use superadmin::statistics::cache::Cache;

#[test]
fn hits_borrow_the_same_value_in_each_instance() {
    struct Stats(u32);
    let mut first = Cache::default();
    let mut second = Cache::new();
    assert!(first.get(1.0).is_none());
    assert!(first.put(1.0, Stats(3)).is_none());
    assert!(second.get(1.0).is_none());
    second.put(1.0, Stats(4));
    let hit = first.get(1.0).unwrap();
    assert!(std::ptr::eq(hit, first.get(2.0).unwrap()));
    assert_eq!(hit.0, 3);
    assert_eq!(second.get(2.0).unwrap().0, 4);
}

#[test]
fn expires_only_beyond_one_minute_from_request_start() {
    let mut cache = Cache::new();
    cache.put(100.0, 7);
    let end = 60_100.0_f64;
    assert_eq!(cache.get(end.next_down()), Some(&7));
    assert_eq!(cache.get(end), Some(&7));
    assert_eq!(cache.get(end.next_up()), None);
}

#[test]
fn stale_lookup_keeps_the_value_for_an_earlier_clock() {
    let mut cache = Cache::new();
    cache.put(10.0, 5);
    assert_eq!(cache.get(70_000.0), None);
    assert_eq!(cache.get(-70_000.0), Some(&5));
    assert_eq!(cache.get(10.0), Some(&5));
    assert_eq!(cache.clear(), Some(5));
}

#[test]
fn nonfinite_times_follow_elapsed_time_comparison() {
    let mut cache = Cache::new();
    cache.put(0.0, 1);
    assert_eq!(cache.get(f64::INFINITY), None);
    assert_eq!(cache.get(f64::NEG_INFINITY), Some(&1));
    assert_eq!(cache.get(f64::NAN), Some(&1));
    cache.put(f64::NAN, 2);
    assert_eq!(cache.get(0.0), Some(&2));
    cache.put(f64::NEG_INFINITY, 3);
    assert_eq!(cache.get(0.0), None);
    cache.put(f64::INFINITY, 4);
    assert_eq!(cache.get(f64::INFINITY), Some(&4));
}

#[test]
fn last_completion_wins_with_its_own_start_time() {
    let mut cache = Cache::new();
    let (older, newer) = (100.0, 200.0);
    assert_eq!(cache.get(older), None);
    assert_eq!(cache.get(newer), None);
    assert_eq!(cache.put(newer, 2), None);
    assert_eq!(cache.get(210.0), Some(&2));
    assert_eq!(cache.put(older, 1), Some(2));
    assert_eq!(cache.get(220.0), Some(&1));
    assert_eq!(cache.get(60_101.0), None);
}

#[test]
fn replacement_and_clear_transfer_ownership_once() {
    let mut cache = Cache::new();
    let first = Rc::new(1);
    let second = Rc::new(2);
    assert!(cache.clear().is_none());
    cache.put(0.0, first.clone());
    assert!(cache.get(90_000.0).is_none());
    let displaced = cache.put(90_000.0, second.clone()).unwrap();
    assert!(Rc::ptr_eq(&first, &displaced));
    drop(displaced);
    assert_eq!(Rc::strong_count(&first), 1);
    let removed = cache.clear().unwrap();
    assert!(Rc::ptr_eq(&second, &removed));
    drop(removed);
    assert_eq!(Rc::strong_count(&second), 1);
    assert!(cache.get(90_000.0).is_none());
    assert!(cache.clear().is_none());
}
