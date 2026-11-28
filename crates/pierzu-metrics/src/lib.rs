//! One module per metric and the list of all metrics.

mod cognitive_complexity;
mod construct_walk;
mod cyclomatic_complexity;
mod eh01;
mod file_length;
mod function_length;
mod nesting_depth;
mod parameter_count;
mod presence;
mod swallowed_errors;
#[cfg(test)]
mod test_support;
mod threshold;

pub use cognitive_complexity::Cognitive;
pub use cyclomatic_complexity::Cyclomatic;
pub use eh01::TypeEscapes;
pub use file_length::FileLength;
pub use function_length::FunctionLength;
pub use nesting_depth::NestingDepth;
pub use parameter_count::ParameterCount;
use pierzu_core::Metric;
pub use swallowed_errors::SwallowedErrors;

pub fn all() -> Vec<Box<dyn Metric>> {
    vec![
        Box::new(Cyclomatic),
        Box::new(Cognitive),
        Box::new(NestingDepth),
        Box::new(FunctionLength),
        Box::new(FileLength),
        Box::new(ParameterCount),
        Box::new(TypeEscapes),
        Box::new(SwallowedErrors::default()),
    ]
}
