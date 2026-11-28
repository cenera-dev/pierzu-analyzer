//! One module per metric and the list of all metrics.

mod cx01;
mod cx02;
mod eh01;
mod nesting;
mod presence;
mod sz01;
#[cfg(test)]
mod test_support;
mod threshold;

pub use cx01::Cyclomatic;
pub use cx02::Cognitive;
pub use eh01::TypeEscapes;
use pierzu_core::{Metric, Registry};
pub use sz01::FunctionLength;

pub fn all() -> Vec<Box<dyn Metric>> {
    vec![
        Box::new(Cyclomatic),
        Box::new(Cognitive),
        Box::new(FunctionLength),
        Box::new(TypeEscapes),
    ]
}

/// Every metric with its default configuration.
pub fn registry() -> Registry {
    let mut registry = Registry::new();
    for metric in all() {
        registry.register(metric);
    }
    registry
}
