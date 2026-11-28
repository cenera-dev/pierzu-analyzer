# DU-01 Exact clones: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **The whole folder is one cross-file run.** Clone groups are built across every file here,
  so every clone family is unique to the files that name it.
- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/du01_cross_file_b.rs` -> `du01_cross_file_b`), then the impl type and fn name as in spec §1.2
  (`du01_cross_file_b::Series::smooth`).
- **C++ unit names:** as spec C1: namespaces and classes only, never the file path (`dsp::Filter::rolling_mean`,
  or just `drain_queue` when there is no namespace).
- **`unit`** is the function that contains the clone fragment. **`line`** is the line of the fragment's
  opening `{` (the `block` / `compound_statement` node). Function bodies keep `{` on the signature's last line.
- **`value`** is the group size; severity is always Warning.
- The comment at the top of each file explains the expectation. Comments are not tokens.

## Candidate sizes (counted as leaf tokens, comments excluded)

| Fixture | Fragment LOC / tokens |
|---|---|
| `du01_same_file_clone` | 16 / 71 (rs), 16 / 61 (cpp) |
| `du01_cross_file_*` | 12-13 / 98 (rs), 13-16 / 116 (cpp) |
| `du01_nested_clone_reports_outer_only` | outer 16 / 89, inner 12 / 72 (rs); outer 16 / 92, inner 12 / 74 (cpp) |
| `du01_inner_block_clone_only` | inner 12 / 69 (rs), 13 / 79 (cpp) |
| `du01_negative_below_min_loc` | 5 / 84 (rs), 5 / 96 (cpp): fails LOC >= 6 |
| `du01_negative_below_min_tokens` | 9 / 26 (rs), 8 / 35 (cpp): fails tokens >= 50 |

## Spec readings and open decisions (conservative where open)

- Maximality is read as: an inner fragment is dropped only when every member of its group lies inside a
  member of one outer group (`du01_nested_clone_reports_outer_only`). When the outer bodies differ, the
  inner clone is reported (`du01_inner_block_clone_only`).
- A clone whose other member is test code is not a group (`edge/du01_edge_clone_with_test_member.*`).
