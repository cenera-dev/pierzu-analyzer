//! One module per metric and the list of all metrics.

mod cognitive_complexity;
mod construct_walk;
mod cyclomatic_complexity;
mod eh01;
mod file_length;
mod nesting_depth;
mod presence;
mod sz01;
mod sz03;
#[cfg(test)]
mod test_support;
mod threshold;

pub use cognitive_complexity::Cognitive;
pub use cyclomatic_complexity::Cyclomatic;
pub use eh01::TypeEscapes;
pub use file_length::FileLength;
pub use nesting_depth::NestingDepth;
use pierzu_core::Metric;
pub use sz01::FunctionLength;
pub use sz03::ParameterCount;

pub fn all() -> Vec<Box<dyn Metric>> {
    vec![
        Box::new(Cyclomatic),
        Box::new(Cognitive),
        Box::new(NestingDepth),
        Box::new(FunctionLength),
        Box::new(FileLength),
        Box::new(ParameterCount),
        Box::new(TypeEscapes),
    ]
}
