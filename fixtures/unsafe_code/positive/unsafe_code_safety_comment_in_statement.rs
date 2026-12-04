// unsafe_code positive: a `// SAFETY:` comment directly above a statement, a tail expression or a match arm counts for
// an `unsafe` block anywhere in it: in an argument (also on a later line), as a receiver, or as a closure's whole body.
// A comment above the function, a `match`, an `if`, a loop or a `let ... else` does not count for blocks inside.
// Expected: Info on lines 42, 48, 53, 63, 68, 74, 116, 123, 131 and 138; Warning on lines 81, 82, 86, 90, 95, 102,
// 109, 110, 144, 146, 153 and 160.
use std::ffi::{CStr, c_char};
use std::ptr;
use std::sync::Once;

mod sys {
    unsafe extern "C" {
        pub fn create_node(tree: *mut u8, node: *mut u32) -> i32;
        pub fn run_pass(tree: *mut u8) -> i32;
        pub fn set_callback(callback: Option<extern "C" fn()>, data: *mut u8);
    }
}

pub struct Error;

fn check(code: i32) -> Result<(), Error> {
    if code == 0 { Ok(()) } else { Err(Error) }
}

extern "C" fn forward() {}

static INSTALL: Once = Once::new();

pub struct Tree {
    raw: *mut u8,
}

impl Tree {
    fn raw(&self) -> *mut u8 {
        self.raw
    }
}

impl Tree {
    pub fn create_node(&self) -> Result<u32, Error> {
        let mut node = 0;
        // SAFETY: the tree is alive, and the node is a local value.
        check(unsafe { sys::create_node(self.raw(), &raw mut node) })?;
        Ok(node)
    }

    pub fn run(&self) -> Result<(), Error> {
        // SAFETY: the pass and the tree are alive.
        check(unsafe { sys::run_pass(self.raw()) })
    }

    pub fn run_twice(&self) -> Result<(), Error> {
        // SAFETY: the tree is alive.
        check(unsafe {
            sys::run_pass(self.raw())
        })?;
        self.run()
    }

    pub fn install(&self) {
        // SAFETY: line one
        // line two
        // line three
        INSTALL.call_once(|| unsafe { sys::set_callback(Some(forward), ptr::null_mut()) });
    }

    pub fn message(&self, message: *const c_char) -> String {
        // SAFETY: `message` is a string that ends with a zero byte.
        unsafe { CStr::from_ptr(message) }.to_string_lossy().into_owned()
    }

    pub fn pick(&self, first: bool) -> i32 {
        match first {
            // SAFETY: the tree is alive.
            true => unsafe { sys::run_pass(self.raw()) },
            false => 0,
        }
    }

    pub fn create_node_without_comment(&self) -> Result<(), Error> {
        let mut node = 0;
        check(unsafe { sys::create_node(self.raw(), &raw mut node) })?;
        check(unsafe { sys::run_pass(self.raw()) })
    }

    pub fn install_without_comment(&self) {
        INSTALL.call_once(|| unsafe { sys::set_callback(Some(forward), ptr::null_mut()) });
    }

    pub fn message_without_comment(&self, message: *const c_char) -> String {
        unsafe { CStr::from_ptr(message) }.to_string_lossy().into_owned()
    }

    // SAFETY: a comment above the function, not above the statement.
    pub fn run_with_comment_above_function(&self) -> Result<(), Error> {
        check(unsafe { sys::run_pass(self.raw()) })
    }

    pub fn install_with_block_in_closure(&self) {
        // SAFETY: the closure has statements of its own, so this comment is not above the block.
        INSTALL.call_once(|| {
            let data = ptr::null_mut();
            unsafe { sys::set_callback(Some(forward), data) }
        });
    }

    pub fn pick_with_comment_above_match(&self, first: bool) -> i32 {
        // SAFETY: one comment above the match does not explain the blocks in its arms.
        match first {
            true => unsafe { sys::run_pass(self.raw()) },
            false => unsafe { sys::run_pass(ptr::null_mut()) },
        }
    }

    pub fn install_in_braces(&self) {
        // SAFETY: the braces of the closure hold only the `unsafe` block.
        INSTALL.call_once(|| { unsafe { sys::set_callback(Some(forward), ptr::null_mut()) } });
    }

    pub fn run_on_a_later_line(&self) -> Result<(), Error> {
        // SAFETY: the `unsafe` block is in an argument on a later line of the statement.
        check_both(
            0,
            unsafe { sys::run_pass(self.raw()) },
        )
    }

    pub fn run_in_a_nested_call_on_a_later_line(&self) -> Result<(), Error> {
        // SAFETY: the `unsafe` block is in a nested call on a later line of the statement.
        check_both(
            0,
            i32::abs(unsafe { sys::run_pass(self.raw()) }),
        )
    }

    #[allow(unused_parens)]
    pub fn install_in_parentheses(&self) {
        // SAFETY: the parentheses of the closure hold only the `unsafe` block.
        INSTALL.call_once(|| (unsafe { sys::set_callback(Some(forward), ptr::null_mut()) }));
    }

    pub fn branch_with_comment_above_if(&self, first: bool) -> i32 {
        // SAFETY: one comment above an `if` does not explain the blocks in its branches.
        if first {
            unsafe { sys::run_pass(self.raw()) }
        } else {
            unsafe { sys::run_pass(ptr::null_mut()) }
        }
    }

    pub fn run_with_comment_above_loop(&self, trees: &[Tree]) {
        // SAFETY: one comment above a loop does not explain the block in its body.
        for tree in trees {
            unsafe { sys::run_pass(tree.raw()) };
        }
    }

    pub fn run_with_comment_above_let_else(&self, tree: Option<&Tree>) -> i32 {
        // SAFETY: one comment above a `let` does not explain the block in its `else`.
        let Some(tree) = tree else {
            return unsafe { sys::run_pass(ptr::null_mut()) };
        };
        tree.run().map_or(1, |()| 0)
    }
}

fn check_both(first: i32, second: i32) -> Result<(), Error> {
    check(first)?;
    check(second)
}
