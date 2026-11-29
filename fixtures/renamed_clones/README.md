# Renamed clones: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **The whole folder is one cross-file run.** Normalized clone groups are built across every file here,
  so every clone family is unique to the files that name it, even after normalization.
- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/renamed_clones_renamed_cross_file_b.rs` -> `renamed_clones_renamed_cross_file_b`), then impl type and fn name (`renamed_clones_renamed_cross_file_b::<Client as Reconnect>::reconnect`).
- **C++ unit names:** namespaces and classes only, never the file path (`rpc::Client::reconnect`,
  or just `fields` when there is no namespace).
- **`unit`** is the function that contains the clone fragment. **`line`** is the line of the fragment's
  opening `{` (the `block` / `compound_statement` node). Function bodies keep `{` on the signature's last line.
- **`value`** is the group size; severity is always Warning.
- The comment at the top of each file explains the expectation. Comments are not tokens.

## What each near-miss proves (all MUST NOT match)

| Fixture | Kept verbatim, so the pair differs |
|---|---|
| `renamed_clones_negative_near_miss_operator` | an operator (`<` vs `>`) |
| `renamed_clones_negative_near_miss_primitive_type` | a primitive type (`u32`/`u64`, `int`/`long`) |
| `renamed_clones_negative_near_miss_bool_literal` | `true` vs `false` |
| `renamed_clones_negative_near_miss_nullptr` (C++) | `nullptr` vs `0` (NUM) |
| `renamed_clones_negative_different_macro_names` (Rust) | macro name (`assert!` vs `debug_assert!`) |
| `renamed_clones_negative_exact_clone` | nothing: it is an exact clone, reported by `exact_clones` and excluded here |
| `renamed_clones_negative_below_min_tokens` | renamed pair, 9 LOC but 26 (rs) / 40 (cpp) tokens: not candidates |

Every positive fragment has LOC >= 12 and >= 73 tokens; nested inner blocks that are not meant to be
candidates stay below 50 tokens.

## Readings of the counting rules and open decisions (conservative where open)

- Maximality as in `exact_clones`: the inner renamed blocks of `renamed_clones_renamed_nested_clone` are not reported.
- A renamed clone whose other member is test code is not a group (`edge/renamed_clones_edge_renamed_with_test_member.*`).
- Not covered on purpose: a normalized group that mixes exact and renamed members (for example two exact
  copies plus one renamed copy). The rule only says "groups already reported by `exact_clones` are not reported again";
  whether the renamed member is still reported is an open decision.
