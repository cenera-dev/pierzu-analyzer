//! The text of units, to see whether two are the same.

use crate::{AnalyzedFile, Unit, UnitKind};
use sha1::{Digest, Sha1};
use std::ops::Range;
use tree_sitter::{Node, Tree};

/// Equal for two units with the same tokens and comments, whatever the white space. Text without any white space would
/// not do: a line end after `//` makes code of a comment.
pub(super) type TextHash = [u8; 20];

/// The hashes of the units of `file`, in their order.
pub(super) fn hashes(file: &AnalyzedFile) -> Vec<TextHash> {
    hashes_of(file, file.units(), |unit| unit.bytes.clone())
}

/// The functions of `file`, in their order, with the hash of their code alone: without the attributes and comments above
/// it.
pub(super) fn function_code_hashes(file: &AnalyzedFile) -> Vec<(&Unit, TextHash)> {
    let functions: Vec<&Unit> = functions(file).collect();
    let hashes = hashes_of(file, functions.iter().copied(), |unit| {
        unit.node_bytes.clone()
    });
    functions.into_iter().zip(hashes).collect()
}

pub(super) fn functions(file: &AnalyzedFile) -> impl Iterator<Item = &Unit> {
    file.units()
        .iter()
        .filter(|unit| unit.kind == UnitKind::Function)
}

fn hashes_of<'a>(
    file: &AnalyzedFile,
    units: impl IntoIterator<Item = &'a Unit>,
    bytes: impl Fn(&Unit) -> Range<usize>,
) -> Vec<TextHash> {
    let mut units = units.into_iter().peekable();
    if units.peek().is_none() {
        return Vec::new();
    }
    let source = file.parsed().source();
    let pieces = pieces(file.parsed().tree(), source.len(), |_| false);
    units
        .map(|unit| {
            let bytes = bytes(unit);
            let from = pieces.partition_point(|piece| piece.start < bytes.start);
            let to = pieces.partition_point(|piece| piece.start < bytes.end);
            let mut hasher = Sha1::new();
            // A file with one function has the text of that function.
            hasher.update([u8::from(unit.kind == UnitKind::File)]);
            for piece in pieces.get(from..to).unwrap_or_default() {
                let text = source.get(piece.clone()).unwrap_or_default();
                let mut words = text.split_whitespace().peekable();
                if words.peek().is_none() {
                    continue;
                }
                for word in words {
                    hasher.update(word);
                    hasher.update(" ");
                }
                hasher.update("\0");
            }
            hasher.finalize().into()
        })
        .collect()
}

/// The leaves of the tree, and what the parser left out between them, in source order; without the leaves that `is_left_out`
/// accepts.
pub(super) fn pieces(
    tree: &Tree,
    length: usize,
    is_left_out: impl Fn(Node) -> bool,
) -> Vec<Range<usize>> {
    let mut pieces = Vec::new();
    let mut end = 0;
    for leaf in leaves(tree.root_node()) {
        let bytes = leaf.byte_range();
        if bytes.start > end {
            pieces.push(end..bytes.start);
        }
        if bytes.end > end {
            if !is_left_out(leaf) {
                pieces.push(bytes.start.max(end)..bytes.end);
            }
            end = bytes.end;
        }
    }
    pieces.push(end..length);
    pieces
}

fn leaves(root: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let mut stack = vec![root];
    std::iter::from_fn(move || {
        while let Some(node) = stack.pop() {
            // A comment is one piece: what it says must not look like code.
            if node.child_count() == 0 || node.is_extra() {
                return Some(node);
            }
            let start = stack.len();
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
            stack[start..].reverse();
        }
        None
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_pieces_have_all_of_the_text_also_when_it_cannot_be_read() {
        let mut parser = tree_sitter::Parser::new();
        let language = tree_sitter_rust::LANGUAGE.into();
        parser.set_language(&language).unwrap();
        for source in [
            "",
            " \n ",
            "fn f() { \"a  b\" }\n",
            "fn f( { @ ` \\ } )\n  ` ",
            "// a\n/* b\n c */",
        ] {
            let tree = parser.parse(source, None).unwrap();
            let mut end = 0;
            for piece in pieces(&tree, source.len(), |_| false) {
                assert_eq!(piece.start, end, "{source}");
                end = piece.end;
            }
            assert_eq!(end, source.len());
        }
    }
}
