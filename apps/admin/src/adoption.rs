#[derive(Debug, Default, PartialEq)]
pub struct Stats {
    pub enabled: u32,
    pub total: f64,
    pub percentage: f64,
}

pub fn eligible<E>(settled: &str, status: impl FnOnce() -> Result<String, E>) -> Result<bool, E> {
    Ok(settled == "fulfilled" && status()? == "OK")
}

pub fn count<E>(rows: u32, mut has_device: impl FnMut(u32) -> Result<bool, E>) -> Result<u32, E> {
    let mut enabled = 0;
    for index in 0..rows {
        if has_device(index)? {
            enabled += 1;
        }
    }
    Ok(enabled)
}

pub fn stats(enabled: u32, total: f64, denominator: f64) -> Stats {
    Stats {
        enabled,
        total,
        percentage: (f64::from(enabled) / denominator * 100.0).round(),
    }
}
