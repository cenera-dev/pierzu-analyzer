pub struct TodoItem {
    pub title: String,
    pub done: bool,
}

pub const HEADER: &str = "TODO list";

/// Counts the todo items that are still open.
pub fn open_todos(items: &[TodoItem]) -> usize {
    items.iter().filter(|item| !item.done).count()
}

pub fn render(items: &[TodoItem]) -> String {
    let mut text = format!("{HEADER}\n");
    for item in items {
        let mark = if item.done { "x" } else { " " };
        text.push_str(&format!("[{mark}] {}\n", item.title));
    }
    text
}
