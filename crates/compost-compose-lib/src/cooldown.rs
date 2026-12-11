use std::time::Duration;

use compost_ui::time::Instant;

/// Allows an action immediately and then once per cooldown period.
pub struct CooldownFunction {
    cooldown: Duration,
    last_trigger: Option<Instant>,
}

impl CooldownFunction {
    pub fn new(cooldown: Duration) -> Self {
        Self {
            cooldown,
            last_trigger: None,
        }
    }

    pub fn should_trigger(&mut self, now: Instant) -> bool {
        if self
            .last_trigger
            .is_some_and(|last| now.saturating_duration_since(last) < self.cooldown)
        {
            return false;
        }
        self.last_trigger = Some(now);
        true
    }
}
