/// Frequency presets for the schedule builder. Each maps to a 5-field cron
/// expression so a user never has to write crontab syntax by hand. `Custom`
/// falls back to the raw expression typed in the cron text field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CronMode {
    Minutes,
    Hourly,
    Daily,
    Weekly,
    Monthly,
    Custom,
}

/// A numeric knob in the builder, so a single stepper helper can drive any of
/// them (the bounds live in [`CronBuilder::bounds`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CronField {
    Interval,
    Minute,
    Hour,
    Dom,
}

/// The schedule builder's working state: a frequency mode plus the knobs that
/// mode reads. [`CronBuilder::to_cron`] renders the active fields into a 5-field
/// cron expression; [`CronBuilder::describe`] renders them into plain English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronBuilder {
    pub mode: CronMode,
    /// Minutes mode: fire every N minutes (1–59).
    pub interval: u32,
    /// Minute-of-hour (0–59) for hourly/daily/weekly/monthly.
    pub minute: u32,
    /// Hour-of-day, UTC (0–23) for daily/weekly/monthly.
    pub hour: u32,
    /// Weekly mode: days to fire on, `0`=Sun … `6`=Sat (empty = every day).
    pub weekdays: Vec<u32>,
    /// Monthly mode: day-of-month (1–31).
    pub dom: u32,
}

impl Default for CronBuilder {
    fn default() -> Self {
        Self {
            mode: CronMode::Daily,
            interval: 15,
            minute: 0,
            hour: 9,
            weekdays: vec![1, 2, 3, 4, 5],
            dom: 1,
        }
    }
}

impl CronBuilder {
    /// Inclusive `(lo, hi)` range for a numeric field.
    pub fn bounds(field: CronField) -> (u32, u32) {
        match field {
            CronField::Interval => (1, 59),
            CronField::Minute => (0, 59),
            CronField::Hour => (0, 23),
            CronField::Dom => (1, 31),
        }
    }

    pub fn value(&self, field: CronField) -> u32 {
        match field {
            CronField::Interval => self.interval,
            CronField::Minute => self.minute,
            CronField::Hour => self.hour,
            CronField::Dom => self.dom,
        }
    }

    /// Nudge a field by `delta`, clamped to its bounds.
    pub fn adjust(&mut self, field: CronField, delta: i64) {
        let (lo, hi) = Self::bounds(field);
        let next = (self.value(field) as i64 + delta).clamp(lo as i64, hi as i64) as u32;
        match field {
            CronField::Interval => self.interval = next,
            CronField::Minute => self.minute = next,
            CronField::Hour => self.hour = next,
            CronField::Dom => self.dom = next,
        }
    }

    /// Comma-separated, sorted, de-duplicated day-of-week field (`*` if empty).
    fn dow_field(&self) -> String {
        if self.weekdays.is_empty() {
            return "*".into();
        }
        let mut d = self.weekdays.clone();
        d.sort_unstable();
        d.dedup();
        d.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
    }

    /// Render the active mode to a 5-field cron expression (min hour dom mon dow).
    /// `Custom` returns empty — the raw text field is authoritative there.
    pub fn to_cron(&self) -> String {
        match self.mode {
            CronMode::Minutes => format!("*/{} * * * *", self.interval),
            CronMode::Hourly => format!("{} * * * *", self.minute),
            CronMode::Daily => format!("{} {} * * *", self.minute, self.hour),
            CronMode::Weekly => format!("{} {} * * {}", self.minute, self.hour, self.dow_field()),
            CronMode::Monthly => format!("{} {} {} * *", self.minute, self.hour, self.dom),
            CronMode::Custom => String::new(),
        }
    }

    /// A plain-English summary of the active mode (no cron literacy required).
    pub fn describe(&self) -> String {
        match self.mode {
            CronMode::Minutes if self.interval == 1 => "Every minute".into(),
            CronMode::Minutes => format!("Every {} minutes", self.interval),
            CronMode::Hourly => format!("Every hour at :{:02}", self.minute),
            CronMode::Daily => format!("Every day at {:02}:{:02} UTC", self.hour, self.minute),
            CronMode::Weekly => format!(
                "{} at {:02}:{:02} UTC",
                weekday_phrase(&self.weekdays),
                self.hour,
                self.minute
            ),
            CronMode::Monthly => format!(
                "Day {} of every month at {:02}:{:02} UTC",
                self.dom, self.hour, self.minute
            ),
            CronMode::Custom => "Custom expression".into(),
        }
    }
}

/// Render a weekday set as "every day", a single name, or a comma-list.
/// Indices are `0`=Sun … `6`=Sat.
fn weekday_phrase(days: &[u32]) -> String {
    const NAMES: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    if days.is_empty() || days.len() == 7 {
        return "Every day".into();
    }
    let mut d = days.to_vec();
    d.sort_unstable();
    d.dedup();
    d.iter()
        .filter_map(|&i| NAMES.get(i as usize).copied())
        .collect::<Vec<_>>()
        .join(", ")
}
