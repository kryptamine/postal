use crate::{
    account::config::NotifyChoice, mail::arrival::Arrival, ui::outside::delivery::Delivery,
};

/// Raises a desktop notification for new mail, as `notify` asks.
pub struct Notifier {
    delivery: Delivery,
    pub notify: NotifyChoice,
}

impl Notifier {
    pub fn new(notify: NotifyChoice) -> Self {
        Self {
            delivery: Delivery::from_env(),
            notify,
        }
    }

    /// Whether to notify while the terminal is `focused`: `None` until it
    /// reports focus, and one that never does, as tmux by default, would
    /// otherwise never notify.
    fn wanted(&self, focused: Option<bool>) -> bool {
        match self.notify {
            NotifyChoice::Unfocused => focused != Some(true),
            NotifyChoice::Always => true,
            NotifyChoice::Never => false,
        }
    }

    /// One notification for the whole batch: its sender and subject when
    /// alone, else how many came and from whom.
    pub fn arrived(&self, arrivals: &[Arrival], focused: Option<bool>) {
        match arrivals {
            _ if !self.wanted(focused) => {}
            [] => {}
            [one] => self.delivery.send(&one.sender, &one.subject),
            several => {
                let mut senders: Vec<&str> = Vec::new();
                for arrival in several {
                    if !senders.contains(&arrival.sender.as_str()) {
                        senders.push(&arrival.sender);
                    }
                }

                let title = format!("{} new messages", several.len());
                self.delivery.send(&title, &senders.join(", "));
            }
        }
    }

    /// The Release `version` this process runs, just installed.
    pub fn installed(&self, version: &str, focused: Option<bool>) {
        if self.wanted(focused) {
            self.delivery
                .send("Postal", &format!("Release {version} installed"));
        }
    }
}
