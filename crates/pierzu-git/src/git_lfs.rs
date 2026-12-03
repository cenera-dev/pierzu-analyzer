//! Files in Git LFS: Git stores a pointer to them, not their code.

const POINTER_HEADER: &[u8] = b"version https://git-lfs.github.com/spec/";
const LONGEST_POINTER: usize = 1024;

/// Git LFS writes a pointer as a few short `key value` lines, with the header first.
pub fn is_lfs_pointer(content: &[u8]) -> bool {
    content.len() <= LONGEST_POINTER
        && content.starts_with(POINTER_HEADER)
        && content.windows(5).any(|bytes| bytes == b"\noid ")
}

pub(crate) fn can_be_pointer(size: usize) -> bool {
    size <= LONGEST_POINTER
}

#[cfg(test)]
mod tests {
    use super::*;

    const POINTER: &str = "version https://git-lfs.github.com/spec/v1\noid sha256:0\nsize 12\n";

    #[test]
    fn a_pointer_has_the_header_first_and_an_oid_line() {
        assert!(is_lfs_pointer(POINTER.as_bytes()));
        assert!(is_lfs_pointer(POINTER.replace('\n', "\r\n").as_bytes()));
        let header = POINTER.split_inclusive('\n').next().unwrap();
        assert!(!is_lfs_pointer(format!("{header}fn f() {{}}\n").as_bytes()));
        assert!(!is_lfs_pointer(format!("// a\n{POINTER}").as_bytes()));
        let long = format!("{POINTER}{}", "x".repeat(LONGEST_POINTER));
        assert!(!is_lfs_pointer(long.as_bytes()));
    }
}
