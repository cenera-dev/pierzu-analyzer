// parameter_count positive: `&mut self` + 5 parameters in a generic impl (generics dropped from the name).
// Expected: Warning, value 5, unit parameter_count_method_in_generic_impl::Store::put.
struct Store<T>(Vec<T>);

impl<T> Store<T> {
    fn put(&mut self, a: T, b: T, c: T, d: T, e: T) {
        self.0.extend([a, b, c, d, e]);
    }
}
