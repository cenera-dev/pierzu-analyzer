use std::ops::Range;

/// The bytes of a file that belong to one piece of code: a span without the holes inside it that belong
/// elsewhere (nested functions, test code).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeRegion {
    span: Range<usize>,
    /// Inside `span`, sorted and disjoint.
    holes: Vec<Range<usize>>,
}

impl CodeRegion {
    /// `holes` may overlap, come in any order and reach outside `span`; only their parts inside it count.
    pub fn new(span: Range<usize>, holes: impl IntoIterator<Item = Range<usize>>) -> Self {
        let mut clipped: Vec<Range<usize>> = holes
            .into_iter()
            .map(|hole| hole.start.max(span.start)..hole.end.min(span.end))
            .filter(|hole| !hole.is_empty())
            .collect();
        clipped.sort_unstable_by_key(|hole| hole.start);
        let mut merged: Vec<Range<usize>> = Vec::with_capacity(clipped.len());
        for hole in clipped {
            match merged.last_mut() {
                Some(last) if hole.start <= last.end => last.end = last.end.max(hole.end),
                _ => merged.push(hole),
            }
        }
        Self {
            span,
            holes: merged,
        }
    }

    pub fn span(&self) -> &Range<usize> {
        &self.span
    }

    pub fn holes(&self) -> &[Range<usize>] {
        &self.holes
    }

    pub fn contains(&self, byte: usize) -> bool {
        if !self.span.contains(&byte) {
            return false;
        }
        let after = self.holes.partition_point(|hole| hole.start <= byte);
        after == 0 || self.holes[after - 1].end <= byte
    }
}

impl From<Range<usize>> for CodeRegion {
    fn from(span: Range<usize>) -> Self {
        Self::new(span, [])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holes_are_clipped_sorted_and_merged() {
        let region = CodeRegion::new(10..50, [30..60, 0..12, 20..25, 22..31, 40..40]);
        assert_eq!(region.holes(), [10..12, 20..50]);
    }

    #[test]
    fn a_region_contains_its_span_outside_the_holes() {
        let region = CodeRegion::new(10..20, [12..14, 16..17]);
        let inside: Vec<usize> = (0..25).filter(|&byte| region.contains(byte)).collect();
        assert_eq!(inside, [10, 11, 14, 15, 17, 18, 19]);
    }
}
