// exact_clones positive (maximality, other side): the function bodies differ, but their `while`
// blocks are identical. The inner blocks are the clone.
// Expected: group of 2 -> Warnings at lines 7 and 26 (value 2), units `drain_queue` and `drain_backlog`.

pub fn drain_queue(queue: &mut Vec<u32>, limit: u32) -> u32 {
    let mut processed = 0;
    while let Some(item) = queue.pop() {
        if item > limit {
            queue.insert(0, item - limit);
            continue;
        }
        processed += item;
        queue.retain(|x| *x != item);
        if processed > limit * 10 || queue.len() > 100 {
            queue.truncate(queue.len() / 2);
            break;
        }
    }
    processed
}

pub fn drain_backlog(queue: &mut Vec<u32>, limit: u32) -> bool {
    let mut processed = 0;
    let before = queue.len();
    queue.sort();
    while let Some(item) = queue.pop() {
        if item > limit {
            queue.insert(0, item - limit);
            continue;
        }
        processed += item;
        queue.retain(|x| *x != item);
        if processed > limit * 10 || queue.len() > 100 {
            queue.truncate(queue.len() / 2);
            break;
        }
    }
    processed > 0 && queue.len() < before
}
