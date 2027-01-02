//! Numbers of the whole machine.

#[derive(Clone, Copy, Default, Debug)]
pub struct Memory {
    pub total: u64,
    pub available: u64,
    pub cached: u64,
    pub swap_total: u64,
    pub swap_free: u64,
}

/// Bytes per second in and out.
#[derive(Clone, Copy, Default, Debug)]
pub struct Flow {
    pub input: f64,
    pub output: f64,
}

#[derive(Clone, Default, Debug)]
pub struct Machine {
    pub cpu: f64,
    /// Percent of each hardware thread.
    pub cores: Vec<f64>,
    pub frequency: Option<f64>,
    pub temperature: Option<f64>,
    pub memory: Memory,
    pub disk: Flow,
    /// Percent of the time in which the busiest disk worked.
    pub disk_busy: f64,
    pub network: Flow,
    pub gpu: Option<Gpu>,
    pub uptime: f64,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Gpu {
    /// Percent of the time in which it did not sleep, whoever used it.
    pub awake: Option<f64>,
    /// Percent of the busiest engine, of the processes that can be read.
    pub programs: f64,
    /// Percent of the engine for videos.
    pub video: f64,
    /// MHz.
    pub speed: Option<f64>,
    /// Bytes that the same processes hold.
    pub memory: u64,
}
