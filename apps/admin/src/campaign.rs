use serde::Serialize;
use std::cell::Cell;

const MAX_WORKERS: usize = 8;

pub fn workers(length: f64) -> usize {
    MAX_WORKERS.min(length as usize)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub ok: usize,
    pub failed: usize,
}

#[derive(Default)]
pub struct Campaign {
    cursor: Cell<usize>,
    tally: Cell<Tally>,
}

impl Campaign {
    pub fn next<T, E>(
        &self,
        length: f64,
        read: impl FnOnce(usize) -> Result<T, E>,
    ) -> Result<Option<T>, E> {
        let index = self.cursor.get();
        if (index as f64) < length {
            let item = read(index)?;
            self.cursor.set(index + 1);
            Ok(Some(item))
        } else {
            Ok(None)
        }
    }

    pub fn record(&self, succeeded: bool) {
        let mut tally = self.tally.get();
        if succeeded {
            tally.ok += 1;
        } else {
            tally.failed += 1;
        }
        self.tally.set(tally);
    }

    pub fn tally(&self) -> Tally {
        self.tally.get()
    }
}
