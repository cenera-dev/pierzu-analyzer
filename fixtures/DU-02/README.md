# DU-02 Renamed clones: fixtures

Rust (`.rs`) and C++ (`.cpp`) fixtures. `positive/` must produce the findings in `expected.json`,
`negative/` and `edge/` must produce none.

## Conventions

- **The whole folder is one cross-file run.** Normalized clone groups are built across every file here,
  so every clone family is unique to the files that name it, even after normalization.
- **Rust unit names:** fixture files are not inside a crate, so the module path is the **file stem**
  (`positive/du02_renamed_cross_file_b.rs` -> `du02_renamed_cross_file_b`), then impl type and fn name as in
  spec §1.2 (`du02_renamed_cross_file_b::<Client as Reconnect>::reconnect`).
- **C++ unit names:** as spec C1: namespaces and classes only, never the file path (`rpc::Client::reconnect`,
  or just `fields` when there is no namespace).
- **`unit`** is the function that contains the clone fragment. **`line`** is the line of the fragment's
  opening `{` (the `block` / `compound_statement` node). Function bodies keep `{` on the signature's last line.
- **`value`** is the group size; severity is always Warning.
- The comment at the top of each file explains the expectation. Comments are not tokens.

## What each near-miss proves (all MUST NOT match)

| Fixture | Kept verbatim, so the pair differs |
|---|---|
| `du02_negative_near_miss_operator` | an operator (`<` vs `>`) |
| `du02_negative_near_miss_primitive_type` | a primitive type (`u32`/`u64`, `int`/`long`) |
| `du02_negative_near_miss_bool_literal` | `true` vs `false` |
| `du02_negative_near_miss_nullptr` (C++) | `nullptr` vs `0` (NUM) |
| `du02_negative_different_macro_names` (Rust) | macro name (`assert!` vs `debug_assert!`) |
| `du02_negative_exact_clone` | nothing: it is an exact clone, reported by DU-01 and excluded here |
| `du02_negative_below_min_tokens` | renamed pair, 9 LOC but 26 (rs) / 40 (cpp) tokens: not candidates |

Every positive fragment has LOC >= 12 and >= 73 tokens; nested inner blocks that are not meant to be
candidates stay below 50 tokens.

## Spec readings and open decisions (conservative where open)

- Maximality as in DU-01: the inner renamed blocks of `du02_renamed_nested_clone` are not reported.
- A renamed clone whose other member is test code is not a group (`edge/du02_edge_renamed_with_test_member.*`).
- Not covered on purpose: a normalized group that mixes exact and renamed members (for example two exact
  copies plus one renamed copy). The spec only says "groups already reported by DU-01 are not reported again";
  whether the renamed member is still reported is an open decision.
