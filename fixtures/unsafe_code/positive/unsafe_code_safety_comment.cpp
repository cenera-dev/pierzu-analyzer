// unsafe_code positive: a `SAFETY:` comment directly above the statement or the expression that holds a
// `reinterpret_cast`, `const_cast` or C-style cast makes it Info. Other places stay a Warning.
#include <cstdint>

struct Node {
    int value;
};

struct NodeView {
    int value;
};

// Info: the comment is above the statement, and the cast goes over two lines.
const NodeView* view_of(const Node* node) {
    // SAFETY: read in place; the layouts are held equal above.
    return reinterpret_cast<const NodeView*>(
        node);
}

// Info: a declaration, and a C-style cast.
std::uintptr_t address_of(const Node* node) {
    // SAFETY: only compared, never read back as a pointer.
    std::uintptr_t address = (std::uintptr_t)node;
    return address;
}

// Info: a block comment, with another comment between it and the code.
int* writable(const int* value) {
    /* SAFETY: the caller owns the value; it is not const. */
    // The API takes a const pointer for historical reasons.
    return const_cast<int*>(value);
}

int sum(const NodeView* first, const NodeView* second) {
    return first->value + second->value;
}

// Info: an argument on its own line, with the comment above it.
int sum_of(const Node* first, const Node* second) {
    return sum(
        // SAFETY: the layouts are held equal above.
        reinterpret_cast<const NodeView*>(first),
        view_of(second));
}

// Warning: a blank line between the comment and the code.
const NodeView* apart(const Node* node) {
    // SAFETY: read in place.

    return reinterpret_cast<const NodeView*>(node);
}

// Warning: the comment is at the end of a code line.
const NodeView* after_code(const Node* node) {
    const Node* same = node; // SAFETY: read in place.
    return reinterpret_cast<const NodeView*>(same);
}

// Warning: `Safety:` is not written in capitals.
const NodeView* lower_case(const Node* node) {
    // Safety: read in place.
    return reinterpret_cast<const NodeView*>(node);
}

// Warning: the comment is above the `if`, not above the statement that holds the cast.
const NodeView* outer(const Node* node) {
    // SAFETY: read in place.
    if (node != nullptr) {
        return reinterpret_cast<const NodeView*>(node);
    }
    return nullptr;
}

// Info stays Info: a numeric `static_cast` with the comment does not change.
int narrow(long long value) {
    // SAFETY: the value is below 1000.
    return static_cast<int>(value);
}

class Holder {
public:
    // Warning: the comment is above the constructor, not above the member initializer.
    // SAFETY: read in place.
    explicit Holder(const Node* node) : view_(reinterpret_cast<const NodeView*>(node)) {}

    // Info: the comment is above the member initializer.
    Holder(const Node* first, const Node* second)
        : other_(nullptr),
          // SAFETY: the layouts are held equal above.
          view_(reinterpret_cast<const NodeView*>(first)) {
        other_ = second;
    }

private:
    const Node* other_ = nullptr;
    const NodeView* view_;
};

// Warning: the comment is above the `if`, and the cast is in its condition.
int value_or_zero(const Node* node) {
    // SAFETY: read in place.
    if (const NodeView* view = reinterpret_cast<const NodeView*>(node)) {
        return view->value;
    }
    return 0;
}

// Warning: a Doxygen comment does not count.
const NodeView* documented(const Node* node) {
    /// SAFETY: read in place.
    return reinterpret_cast<const NodeView*>(node);
}

// Info for the initializer, Warning for the condition and the update: the comment above a `for` explains only its
// initializer, which runs once.
int total_of(const Node* first, const Node* end) {
    int total = 0;
    // SAFETY: the layouts are held equal above.
    for (const NodeView* view = reinterpret_cast<const NodeView*>(first); view != (const NodeView*)end; view = (const NodeView*)(first + total)) {
        total += view->value;
    }
    return total;
}

// Warning: the comment is above the `do`, and the cast is in its condition.
int settled_value(const Node* node) {
    int value = 0;
    // SAFETY: read in place.
    do {
        value = node->value;
    } while (reinterpret_cast<const NodeView*>(node)->value != value);
    return value;
}
