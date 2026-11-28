//! One module per metric and the list of all metrics.

mod cx01;

pub use cx01::Cyclomatic;
use pierzu_core::{Metric, Registry};

pub fn all() -> Vec<Box<dyn Metric>> {
    vec![Box::new(Cyclomatic)]
}

/// Every metric with its default configuration.
pub fn registry() -> Registry {
    let mut registry = Registry::new();
    for metric in all() {
        registry.register(metric);
    }
    registry
}
