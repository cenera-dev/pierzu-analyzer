// Inline modules add to the module path; a `mod x;` declaration adds nothing.
mod declared;

mod outer {
    pub fn top() {}

    pub mod inner {
        pub fn deep() {}

        impl super::Thing {
            pub fn method() {}
        }
    }
}

fn holder() {
    struct Local;

    impl Local {
        fn local_method() {}
    }
}
