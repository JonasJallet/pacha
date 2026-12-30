use std::time::Instant;

#[derive(Debug)]
pub(super) enum Clock {
    Since(Instant),
    #[cfg(test)]
    At(f64),
}

impl Clock {
    pub(super) fn start() -> Self {
        Self::Since(Instant::now())
    }

    pub(super) fn now(&self) -> f64 {
        match self {
            Self::Since(start) => start.elapsed().as_secs_f64(),
            #[cfg(test)]
            Self::At(seconds) => *seconds,
        }
    }
}
