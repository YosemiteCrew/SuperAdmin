use std::future::Future;

const PAGE_SIZE: usize = 25;

#[derive(Debug, PartialEq)]
pub struct Window {
    pub offset: f64,
    pub limit: usize,
}

pub struct Legacy<T> {
    pub matches: Vec<T>,
    /// Any valid event before filtering.
    pub has_events: bool,
}

/// One request with its filters bound. Rows are public events, newest first.
pub trait Source: Send {
    type Event: Send;
    type Error;

    fn count(&mut self) -> impl Future<Output = Result<usize, Self::Error>> + Send;
    /// None requests all matching rows.
    fn rows(
        &mut self,
        window: Option<Window>,
    ) -> impl Future<Output = Result<Vec<Self::Event>, Self::Error>> + Send;
    fn any_durable(&mut self) -> impl Future<Output = Result<bool, Self::Error>> + Send;
    fn legacy(&mut self) -> impl Future<Output = Result<Legacy<Self::Event>, Self::Error>> + Send;
}

#[derive(Debug, PartialEq)]
pub struct AuditPage<T> {
    pub items: Vec<T>,
    pub page: f64,
    pub total_pages: f64,
    pub total: usize,
    pub has_events: bool,
    pub unavailable: bool,
}

impl<T> AuditPage<T> {
    fn empty(has_events: bool) -> Self {
        Self {
            items: Vec::new(),
            page: 1.0,
            total_pages: 1.0,
            total: 0,
            has_events,
            unavailable: false,
        }
    }
}

pub async fn get_audit_event_page<S: Source>(
    source: &mut S,
    requested: f64,
) -> AuditPage<S::Event> {
    read_page(source, requested)
        .await
        .unwrap_or_else(|_| AuditPage {
            unavailable: true,
            ..AuditPage::empty(false)
        })
}

async fn read_page<S: Source>(
    source: &mut S,
    requested: f64,
) -> Result<AuditPage<S::Event>, S::Error> {
    let count = source.count().await?;
    let legacy = if count == 0 {
        if source.any_durable().await? {
            return Ok(AuditPage::empty(true));
        }
        Some(source.legacy().await?)
    } else {
        None
    };
    let total = legacy.as_ref().map_or(count, |log| log.matches.len());
    let page = super::page(total as f64, requested, PAGE_SIZE as f64);
    let (items, has_events) = match legacy {
        Some(log) => {
            let start = page.start as usize;
            let items = log
                .matches
                .into_iter()
                .skip(start)
                .take(page.end as usize - start)
                .collect();
            (items, log.has_events)
        }
        None => {
            let window = Window {
                offset: page.start,
                limit: PAGE_SIZE,
            };
            (source.rows(Some(window)).await?, true)
        }
    };
    Ok(AuditPage {
        items,
        page: page.number,
        total_pages: page.pages,
        total,
        has_events,
        unavailable: false,
    })
}

pub async fn get_filtered_audit_events<S: Source>(
    source: &mut S,
) -> Result<Vec<S::Event>, S::Error> {
    let rows = source.rows(None).await?;
    if !rows.is_empty() || source.any_durable().await? {
        return Ok(rows);
    }
    Ok(source.legacy().await?.matches)
}
