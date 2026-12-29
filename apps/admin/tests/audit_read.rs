use std::task::{Context, Poll, Waker};
use superadmin::audit::read::{
    AuditPage, Legacy, Source, Window, get_audit_event_page as page,
    get_filtered_audit_events as export,
};

#[derive(Debug, PartialEq, Clone, Copy)]
enum Call {
    Count,
    Rows,
    Any,
    History,
}
use Call::*;

#[derive(Default)]
struct Store {
    count: usize,
    rows: Vec<usize>,
    any: bool,
    legacy: Vec<usize>,
    valid: bool,
    fail: Option<Call>,
    calls: Vec<Call>,
    windows: Vec<Option<Window>>,
}

impl Store {
    async fn record(&mut self, call: Call) -> Result<(), Call> {
        self.calls.push(call);
        let mut first = true;
        std::future::poll_fn(|cx| {
            if std::mem::take(&mut first) {
                cx.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(())
            }
        })
        .await;
        if self.fail == Some(call) {
            Err(call)
        } else {
            Ok(())
        }
    }
}

impl Source for Store {
    type Event = usize;
    type Error = Call;

    async fn count(&mut self) -> Result<usize, Call> {
        self.record(Count).await?;
        Ok(self.count)
    }

    async fn rows(&mut self, window: Option<Window>) -> Result<Vec<usize>, Call> {
        self.windows.push(window);
        self.record(Rows).await?;
        Ok(self.rows.clone())
    }

    async fn any_durable(&mut self) -> Result<bool, Call> {
        self.record(Any).await?;
        Ok(self.any)
    }

    async fn legacy(&mut self) -> Result<Legacy<usize>, Call> {
        self.record(History).await?;
        Ok(Legacy {
            matches: self.legacy.clone(),
            has_events: self.valid,
        })
    }
}

fn run<F: Future + Send>(future: F) -> F::Output {
    let mut cx = Context::from_waker(Waker::noop());
    let mut future = std::pin::pin!(future);
    for _ in 0..4 {
        if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
    }
    panic!("unexpected extra read")
}

#[test]
fn durable_window_preserves_count_even_after_deletion() {
    for rows in [vec![4, 1], vec![]] {
        let mut s = Store {
            count: 52,
            rows: rows.clone(),
            ..Store::default()
        };
        let result = run(page(&mut s, 99.0));
        assert_eq!(s.calls, [Count, Rows]);
        assert_eq!(
            s.windows,
            [Some(Window {
                offset: 50.0,
                limit: 25
            })]
        );
        assert_eq!(
            result,
            AuditPage {
                items: rows,
                page: 3.0,
                total_pages: 3.0,
                total: 52,
                has_events: true,
                unavailable: false
            }
        );
    }
}

#[test]
fn unrelated_durable_rows_hide_stale_history() {
    let mut s = Store {
        any: true,
        legacy: vec![9],
        valid: true,
        ..Store::default()
    };
    assert_eq!(
        run(page(&mut s, 4.0)),
        AuditPage {
            items: vec![],
            page: 1.0,
            total_pages: 1.0,
            total: 0,
            has_events: true,
            unavailable: false
        }
    );
    assert_eq!(run(export(&mut s)), Ok(vec![]));
    assert_eq!(s.calls, [Count, Any, Rows, Any]);
}

#[test]
fn legacy_slices_matches_but_reports_unfiltered_presence() {
    for valid in [true, false] {
        let mut s = Store {
            valid,
            ..Store::default()
        };
        let empty = run(page(&mut s, -2.0));
        assert_eq!(empty.has_events, valid);
        assert!(!empty.unavailable);
        assert_eq!(s.calls, [Count, Any, History]);
    }
    let mut s = Store {
        valid: true,
        legacy: (1..=27).rev().collect(),
        ..Store::default()
    };
    let last = run(page(&mut s, 3.0));
    assert_eq!(last.items, [2, 1]);
    assert_eq!((last.page, last.total_pages, last.total), (2.0, 2.0, 27));
    assert_eq!(run(export(&mut s)), Ok(s.legacy.clone()));
    assert_eq!(s.calls, [Count, Any, History, Rows, Any, History]);
}

#[test]
fn consecutive_history_pages_cover_every_match_once() {
    let mut store = Store {
        valid: true,
        legacy: (1..=77).rev().collect(),
        ..Store::default()
    };
    for (number, expected) in [(1, 53..=77), (2, 28..=52), (3, 3..=27), (4, 1..=2)] {
        let result = run(page(&mut store, f64::from(number)));
        assert_eq!(
            result.items,
            expected.rev().collect::<Vec<_>>(),
            "page {number}"
        );
        assert_eq!(result.page, f64::from(number));
        assert_eq!((result.total_pages, result.total), (4.0, 77));
        assert!(result.has_events && !result.unavailable);
    }
    assert_eq!(store.calls, [Count, Any, History].repeat(4));
    assert!(store.windows.is_empty());
}

#[test]
fn page_failures_are_unavailable_and_stop_immediately() {
    for calls in [
        vec![Count],
        vec![Count, Rows],
        vec![Count, Any],
        vec![Count, Any, History],
    ] {
        let mut s = Store {
            count: usize::from(calls.contains(&Rows)),
            fail: calls.last().copied(),
            ..Store::default()
        };
        assert_eq!(
            run(page(&mut s, 2.0)),
            AuditPage {
                items: vec![],
                page: 1.0,
                total_pages: 1.0,
                total: 0,
                has_events: false,
                unavailable: true
            }
        );
        assert_eq!(s.calls, calls);
    }
}

#[test]
fn export_propagates_each_read_error() {
    for calls in [vec![Rows], vec![Rows, Any], vec![Rows, Any, History]] {
        let fail = *calls.last().unwrap();
        let mut s = Store {
            fail: Some(fail),
            ..Store::default()
        };
        assert_eq!(run(export(&mut s)), Err(fail));
        assert_eq!(s.calls, calls);
    }
}

#[test]
fn unbounded_export_and_page_resume_independently() {
    let mut a = Store {
        rows: (1..=5000).rev().collect(),
        ..Store::default()
    };
    let mut b = Store {
        count: 1,
        rows: vec![5001],
        ..Store::default()
    };
    {
        let mut all = std::pin::pin!(export(&mut a));
        assert!(
            all.as_mut()
                .poll(&mut Context::from_waker(Waker::noop()))
                .is_pending()
        );
        assert_eq!(run(page(&mut b, 0.0)).items, [5001]);
        assert_eq!(run(all), Ok((1..=5000).rev().collect()));
    }
    assert_eq!(a.calls, [Rows]);
    assert_eq!(a.windows, [None]);
    assert_eq!(b.calls, [Count, Rows]);
}
