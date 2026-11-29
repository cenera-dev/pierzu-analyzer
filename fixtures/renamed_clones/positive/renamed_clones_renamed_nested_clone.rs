// renamed_clones positive (maximality): renamed function bodies whose inner `for` blocks are also
// renamed clones. Only the outer bodies are reported.
// Expected: group of 2 -> Warnings at lines 5 and 21 (value 2); nothing for lines 7 and 23.

pub fn scale_rows(grid: &mut [Vec<f32>], limit: f32) -> u32 {
    let mut touched = 0;
    for row in grid.iter_mut() {
        let mut peak = 0.0;
        for cell in row.iter() {
            peak = cell.abs().max(peak);
        }
        if peak > limit && peak.is_normal() {
            for cell in row.iter_mut() {
                *cell = (*cell / peak).clamp(-1.0, 1.0);
            }
            touched += 1;
        }
    }
    touched
}

pub fn scale_frames(frames: &mut [Vec<f32>], cutoff: f32) -> u32 {
    let mut changed = 0;
    for frame in frames.iter_mut() {
        let mut top = 0.5;
        for sample in frame.iter() {
            top = sample.abs().max(top);
        }
        if top > cutoff && top.is_normal() {
            for sample in frame.iter_mut() {
                *sample = (*sample / top).clamp(-2.0, 2.0);
            }
            changed += 1;
        }
    }
    changed
}
