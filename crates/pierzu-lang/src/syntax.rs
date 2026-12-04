//! Small questions metrics ask about syntax nodes, so metrics never name a language's node kinds, and how a
//! language's names and literals read in a clone token stream. Each answers one language's grammar; the counting
//! rules stay in the metric.

use tree_sitter::Node;

/// What a name or a literal becomes in a normalized token stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placeholder {
    Name,
    Lifetime,
    String,
    Char,
    Integer,
    Float,
    /// C++ has one literal kind for integers and floating-point numbers.
    Number,
}

impl Placeholder {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Name => "ID",
            Self::Lifetime => "LT",
            Self::String => "STR",
            Self::Char => "CHR",
            Self::Integer => "INT",
            Self::Float => "FLT",
            Self::Number => "NUM",
        }
    }
}

/// How a token stream reads a node that is not a plain leaf or a node read through its children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenRole {
    /// Left out with everything inside, like a comment (C++ preprocessor lines).
    Ignored,
    /// As written even in the normalized stream, leaf by leaf (a macro name, `std::assert`).
    Verbatim,
    /// One token, replaced by its placeholder in the normalized stream.
    Normalized(Placeholder),
}

pub trait Syntax: Send + Sync {
    /// The node's insides belong to another unit or are not code Pierzu reads (a nested function, a macro's
    /// token tree), so a walk over a function skips them.
    fn is_opaque(&self, node: Node) -> bool;

    /// A decision of the function: `if` (each `else if` too), `while`, `for`, a C++ `do`, `?:`, `catch`, a Rust
    /// match guard and `let ... else`, and a multi-way branch as a whole (a `match` with two arms or more, a
    /// `switch` with a `case` that has a value). Not `else`, `default` or `loop`.
    fn is_conditional(&self, node: Node) -> bool;

    /// A closure or a lambda, without the allocation of [`Syntax::construct`].
    fn is_closure(&self, node: Node) -> bool;

    /// The condition that `node` holds, when it decides a branch or loop where `&&` / `||` count as paths: Rust
    /// `if`, `while` and a match guard; C++ `if`, `for`, `while`, `do` and `?:`, but not the init-statement of an
    /// `if`. `node` is the branch itself, or the part of it that holds the condition.
    fn condition<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>>;

    /// The operator of a boolean sequence the node applies: `a && b`, `a || b` (C++ also `and` / `or`), a Rust
    /// `let` chain (`&&`).
    fn boolean_operator(&self, node: Node) -> Option<BooleanOperator>;

    /// How many `&&` / `||` operators the node itself applies. Default: one for a boolean operator.
    fn boolean_operators(&self, node: Node) -> usize {
        usize::from(self.boolean_operator(node).is_some())
    }

    /// The control-flow construct the node is, with its bodies; `None` for anything else.
    fn construct<'tree>(&self, node: Node<'tree>) -> Option<Construct<'tree>>;

    /// A jump to a label: Rust `break 'a` / `continue 'a`, C++ `goto`.
    fn is_labeled_jump(&self, node: Node) -> bool;

    /// Generic or template arguments (`::<Vec<u8>>`, `<int>`), which are not part of a called name.
    fn is_type_arguments(&self, node: Node) -> bool;

    /// The name that `node` calls when it is a call: `f` in `f(..)`, `a::f(..)`, `x.f(..)` and `f::<T>(..)`.
    fn called_name<'tree>(&self, node: Node<'tree>) -> Option<Node<'tree>>;

    /// Whether `name` is a name that a function gives to a parameter or a local: Rust a name in the pattern of a
    /// parameter, `let`, `for`, closure, `if let`, `while let` or match arm, except one that starts with a capital
    /// letter (a constant or an enum variant); C++ the declared name of a parameter, a lambda or `catch` parameter, a
    /// local variable or a structured binding.
    fn declares_local(&self, name: Node, source: &str) -> bool;

    /// The names of the type parameters that `node` itself declares: Rust those of an item with type parameters
    /// (`fn f<T>`, `impl<T>`, `trait Tr<T>`), not lifetimes or `const` parameters; C++ those of a template
    /// (`template <typename T, class... P, typename D = int>`), not its values, a parameter that a concept
    /// constrains (`template <std::integral T>`) or a template template parameter.
    fn declared_type_parameters<'tree>(&self, node: Node<'tree>) -> Vec<Node<'tree>>;

    /// Whether the leaf `name` names a type, which a copy for another type renames; Rust not the `Key` of
    /// `Event::Key { code }`, which can be an enum variant.
    fn is_type_name(&self, name: Node) -> bool;

    /// Whether the leaf `name` can be a type parameter used as a value or a scope (`T(..)`, `T::f`): not the end of a
    /// path such as the variant `L` of `Either::L`.
    fn may_use_type_parameter(&self, name: Node) -> bool;

    /// Whether `node` calls `function` itself. `own_path` is the function's qualified unit name split at `::`
    /// (`["geo", "Rect", "area"]`). Rust: `f(..)` in a free function, `Self::f(..)` or `self.f(..)` in a method.
    /// C++: `f(..)`, `this->f(..)`, or a call whose written scope ends the function's own (`Rect::f(..)`).
    fn is_recursive_call(
        &self,
        function: Node,
        own_path: &[&str],
        node: Node,
        source: &str,
    ) -> bool;

    /// How a clone token stream reads `node`, whose parent in the stream is `parent` (`None` for the fragment
    /// itself), when it is not a plain token: a name or literal, a macro name, or code clones never compare.
    /// `None`: a leaf is one token as written, any other node is read through its children.
    fn token_role(&self, node: Node, parent: Option<Node>) -> Option<TokenRole>;

    /// The parameters a caller passes to `function`, in order: not the receiver (`self`, C++'s implicit `this`)
    /// and not template parameters. A destructured parameter is one; C++ `(void)` has none and a C++ C-style
    /// `...` is one (a Rust C-variadic is not counted). `source` is the file's text.
    fn parameters<'tree>(&self, function: Node<'tree>, source: &str) -> Vec<Node<'tree>>;

    /// The name by which the body of a function is expected to read `parameter`, one of [`Syntax::parameters`].
    /// `None` for a parameter without a name, a destructured one, and one marked unused on purpose (Rust `_`,
    /// `_name`; C++ `[[maybe_unused]]`).
    fn name_of_parameter_to_read<'source>(
        &self,
        parameter: Node,
        source: &'source str,
    ) -> Option<&'source str>;

    /// Whether the body of `function` is one constant result and nothing else, which reads no parameter. Rust: a
    /// literal, `None`, `Ok(())`, `Ok` of a literal, `Vec::new()`, `String::new()`, `T::default()` or an empty
    /// `T {}`, with or without `return`. C++: `return` of a literal, `true`, `false`, `nullptr`, `{}` or `T{}`. A
    /// negative number is not a literal here.
    fn returns_only_a_constant(&self, function: Node, source: &str) -> bool;

    /// Whether a constant result of `function` can have a reason outside the function. Other code sets its signature:
    /// a Rust trait method or `extern` function; a C++ `virtual`, `override` or `final` method, a method of a class
    /// with a base class, an explicit specialization, `main`, or a function in `extern "C"`. Or it runs at compile time
    /// (`const fn`, `constexpr`, `consteval`). Or the author allows it (Rust `#[allow(unused_variables)]` on the
    /// function or its `impl` block). A function defined with its scope is left to
    /// [`Language::declares_plain_member`](crate::Language::declares_plain_member).
    fn may_return_a_constant_on_purpose(&self, function: Node, source: &str) -> bool;

    /// Whether `function` implements a method that other code declares, so it cannot be replaced by a call of a similar
    /// function: a Rust trait method; a C++ `virtual`, `override` or `final` method, or a method of a class with a base
    /// class.
    fn implements_an_interface(&self, function: Node, source: &str) -> bool;

    /// Whether `function` is written with the scope it belongs to, outside that scope (C++ `int Cart::count(int) {..}`,
    /// `int shop::tax(int) {..}`). Default: no.
    fn is_defined_with_its_scope(&self, _function: Node, _source: &str) -> bool {
        false
    }

    /// The declaration of `function` (everything before its body, a `template <...>` header too), in a language
    /// where a function can have a const and a non-const overload (C++). `None` in other languages.
    fn const_declaration(&self, _function: Node, _source: &str) -> Option<ConstDeclaration> {
        None
    }

    /// A cast in the non-const overload of a member function that removes `const` from what the const overload of
    /// the same name returns (C++: `T& at(i) { return const_cast<T&>(std::as_const(*this).at(i)); }`): an idiom that
    /// unsafe code rules skip and that a query can't tell apart. Default: no.
    fn removes_const_from_const_overload(&self, _cast: Node, _source: &str) -> bool {
        false
    }

    /// Unsafe code, or a C++ cast that bypasses the type system, that a `SAFETY:` comment explains. Default: no.
    fn has_safety_comment(&self, _unsafe_code: Node, _source: &str) -> bool {
        false
    }

    /// A block of statements: Rust `block`, C++ `compound_statement`. Clone detection compares these fragments.
    fn is_block(&self, node: Node) -> bool;
}

/// A function declaration as tokens joined by spaces, written and without its `const` qualifiers: two overloads
/// that differ only in `const` have different `written` and the same `without_const`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstDeclaration {
    pub written: String,
    pub without_const: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BooleanOperator {
    And,
    Or,
}

/// A control-flow construct and the nodes that are its bodies (what sits one level deeper inside it; not its
/// condition). Each metric decides which kinds it counts and which nest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Construct<'tree> {
    pub kind: ConstructKind,
    pub bodies: Vec<Node<'tree>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConstructKind {
    If,
    /// The `if` of an `else if`, a sibling of the `if` before it.
    ElseIf,
    /// A final `else` branch (not the `else` of `let ... else`).
    Else,
    /// `match`, `switch`.
    Switch,
    /// `for`, `while`, `loop`, `do`.
    Loop,
    /// Rust `let ... else`.
    LetElse,
    /// C++ `?:`.
    Ternary,
    /// A C++ `try` statement.
    Try,
    Catch,
    /// Closures and lambdas.
    Closure,
    /// A block with a keyword of its own: Rust `unsafe { }`, `async { }`. Not a plain `{ }`.
    MarkedBlock,
}
