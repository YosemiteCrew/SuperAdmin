use super::Database;
use super::rights::{Counts, Summary, Unavailable};
use superadmin::signals::{valid_contact_id, valid_request_type};
use url::form_urlencoded;

pub struct Register {
    pub subject_email: Option<String>,
    pub kind: Option<String>,
    pub observed_at_ms: i64,
    pub requests: Vec<Summary>,
    pub counts: Counts,
}

fn single(query: &str, name: &str, valid: fn(&str) -> bool) -> Option<String> {
    let mut values = form_urlencoded::parse(query.as_bytes())
        .filter_map(|(key, value)| (key == name).then_some(value));
    let value = values.next()?;
    (values.next().is_none() && valid(&value)).then(|| value.into_owned())
}

async fn read(
    query: &str,
    contact: impl AsyncFnOnce(&str) -> Result<Option<String>, Unavailable>,
    now: impl FnOnce() -> Option<i64>,
    list: impl AsyncFnOnce() -> Result<Vec<Summary>, Unavailable>,
    totals: impl AsyncFnOnce(i64) -> Result<Counts, Unavailable>,
) -> Result<Register, Unavailable> {
    let kind = single(query, "type", valid_request_type);
    let subject_email = match single(query, "fromContact", valid_contact_id) {
        Some(id) => contact(&id).await?,
        None => None,
    };
    let observed_at_ms = now().ok_or(Unavailable)?;
    let (requests, counts) = tokio::try_join!(biased; list(), totals(observed_at_ms))?;
    Ok(Register {
        subject_email,
        kind,
        observed_at_ms,
        requests,
        counts,
    })
}

impl Database {
    pub async fn request_register(&self, query: &str) -> Result<Register, Unavailable> {
        read(
            query,
            async |id| self.contact_email(id).await.map_err(|_| Unavailable),
            super::time::now,
            async || self.data_requests().await,
            async |now| self.data_request_counts(now).await,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, future::pending, time::Duration};

    fn counts() -> Counts {
        Counts {
            total: 3,
            open: 2,
            overdue: 1,
        }
    }

    async fn observe_reads(
        query: &str,
        expected: &[&str],
        contact: Result<Option<String>, Unavailable>,
        now: Option<i64>,
    ) -> Result<Register, Unavailable> {
        let next = Cell::new(0);
        let visit = |name: &str| {
            let index = next.get();
            assert_eq!(expected.get(index).copied(), Some(name), "unexpected read");
            next.set(index + 1);
        };
        let page = read(
            query,
            async |id| {
                visit(id);
                contact
            },
            || {
                visit("clock");
                now
            },
            async || {
                visit("list");
                Ok(vec![])
            },
            async |instant| {
                visit("counts");
                assert_eq!(Some(instant), now);
                Ok(counts())
            },
        )
        .await;
        assert_eq!(next.get(), expected.len());
        page
    }

    #[tokio::test]
    async fn repeated_or_invalid_contacts_never_supply_an_address() {
        for query in [
            "",
            "fromContact=",
            "fromContact=other&fromContact=other",
            "fromContact=other&from%43ontact=",
            "fromContact=bad%2Fvalue",
            "fromContact=not+an+id",
            "fromContact=gr%C3%BCn",
            "subjectEmail=sender%40example.invalid",
        ] {
            let page = observe_reads(
                &format!("type=rectification&{query}"),
                &["clock", "list", "counts"],
                Err(Unavailable),
                Some(0),
            )
            .await
            .unwrap();
            assert_eq!(page.subject_email, None);
            assert_eq!(page.kind.as_deref(), Some("rectification"));
        }
    }

    #[tokio::test]
    async fn the_type_is_independent_of_contact_lookup() {
        for suffix in [
            "",
            "type=Access",
            "type=unknown",
            "type=access&type=access",
            "type=erasure&ty%70e=access",
        ] {
            let page = observe_reads(
                &format!("fromContact=one%2Dtwo_3&{suffix}"),
                &["one-two_3", "clock", "list", "counts"],
                Ok(Some("sender@example.invalid".into())),
                Some(1),
            )
            .await
            .unwrap();
            assert_eq!(page.kind, None);
            assert_eq!(
                page.subject_email.as_deref(),
                Some("sender@example.invalid")
            );
        }
    }

    #[tokio::test]
    async fn one_instant_after_lookup_governs_both_reads() {
        let step = Cell::new(0);
        let work = read(
            "fromContact=gone&type=%6Fbjection&subjectEmail=ignored",
            async |id| {
                assert_eq!(id, "gone");
                tokio::task::yield_now().await;
                assert_eq!(step.replace(1), 0);
                Ok(None)
            },
            || {
                assert_eq!(step.replace(2), 1);
                Some(86_399_999)
            },
            async || {
                assert_eq!(step.replace(3), 2);
                tokio::task::yield_now().await;
                assert_eq!(step.replace(5), 4);
                Ok(vec![Summary {
                    id: "first".into(),
                    subject_email: "original@example.invalid".into(),
                    kind: "custom".into(),
                    status: "received".into(),
                    received_at: 0,
                    due_at: 86_400_000,
                }])
            },
            async |ms| {
                assert_eq!(step.replace(4), 3);
                assert_eq!(ms, 86_399_999);
                Ok(counts())
            },
        );
        let page = work.await.unwrap();
        assert_eq!(step.get(), 5);
        assert_eq!(page.subject_email, None);
        assert_eq!(page.kind.as_deref(), Some("objection"));
        assert_eq!(page.observed_at_ms, 86_399_999);
        assert_eq!(page.requests.len(), 1);
        assert_eq!(page.requests[0].id, "first");
        assert_eq!(page.requests[0].kind, "custom");
        assert_eq!(page.counts, counts());
    }

    #[tokio::test]
    async fn an_unavailable_clock_stops_before_both_queue_reads() {
        let result = observe_reads("type=access", &["clock"], Err(Unavailable), None).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn failed_contact_read_stops_before_the_queue() {
        let result = observe_reads(
            "fromContact=missing",
            &["missing"],
            Err(Unavailable),
            Some(1),
        )
        .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn a_failed_read_does_not_wait_for_the_other_or_return_partial_results() {
        for (fail_list, delayed) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut lookups = 0;
            let query = if delayed {
                "fromContact=gone&type=access"
            } else {
                "type=access"
            };
            let work = read(
                query,
                async |id| {
                    assert!(delayed, "unexpected lookup");
                    assert_eq!(id, "gone");
                    lookups += 1;
                    Ok(None)
                },
                || Some(0),
                async || {
                    if fail_list {
                        if delayed {
                            tokio::task::yield_now().await;
                        }
                        Err(Unavailable)
                    } else {
                        pending().await
                    }
                },
                async |_| {
                    if fail_list {
                        pending().await
                    } else {
                        if delayed {
                            tokio::task::yield_now().await;
                        }
                        Err(Unavailable)
                    }
                },
            );
            let result = tokio::time::timeout(Duration::from_secs(2), work)
                .await
                .unwrap();
            assert!(result.is_err());
            assert_eq!(lookups, usize::from(delayed));
        }
    }
}
