//! One module per metric, the list of all metrics, and loading the files they run on.

mod cx01;
mod load;

pub use cx01::Cyclomatic;
pub use load::{Loaded, load};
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
