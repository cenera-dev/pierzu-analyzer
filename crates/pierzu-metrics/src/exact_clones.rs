//! Exact clones: blocks with the same tokens, whitespace and comments aside.

use crate::clones::{self, THRESHOLDS};
use pierzu_core::{Ctx, Finding, Metric, MetricConfig, Scope};
use pierzu_lang::Stream;

pub struct ExactClones;

impl Metric for ExactClones {
    fn id(&self) -> &'static str {
        "DU-01"
    }

    fn version(&self) -> u32 {
        1
    }

    fn scope(&self) -> Scope {
        Scope::CrossFile
    }

    fn default_config(&self) -> MetricConfig {
        MetricConfig {
            thresholds: Some(THRESHOLDS),
        }
    }

    fn run(&self, ctx: &Ctx) -> Vec<Finding> {
        let fragments = clones::fragments(ctx.all_files);
        let groups = clones::clone_groups(&fragments, Stream::Exact);
        clones::findings(self, ctx, &fragments, &groups, Stream::Exact, "exact clone")
    }
}
