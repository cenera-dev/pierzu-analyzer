// stubs negative: marker words in string literals and identifiers are not comments, and a
// function called `todo` is not the `todo!` macro.
// Expected: no findings.

pub fn todo(list: &mut Vec<String>) {
    let todo_count = list.len();
    list.push(String::from("TODO: buy milk"));
    list.push(format!("FIXME #{todo_count}"));
}

pub fn caller(list: &mut Vec<String>) {
    todo(list);
}
