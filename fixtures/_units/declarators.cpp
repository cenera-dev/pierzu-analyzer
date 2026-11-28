// Names behind pointer, reference and parenthesized declarators, templates and casts.
[[nodiscard]] int plain(void) { return 0; }
int* pointer() { return nullptr; }
int& reference() { static int x; return x; }
int (*function_pointer())(int) { return nullptr; }
auto trailing() -> int { return 1; }

template <>
void specialized<int>() {}

template <typename T>
struct Box {
    void* operator new(unsigned long size) { return nullptr; }
    void operator()(int) {}
    friend bool operator<(Box, Box) { return true; }
};

template <>
struct Box<char> {
    void only_char() {}
};

geo::Rect<int>::operator bool() const { return true; }

extern "C" {
void exported() {}
}

void outer() {
    struct Local {
        void method() {}
    };
}

struct {
    void anonymous_member() {}
} instance;

struct Conversions {
    operator char() const { return 'c'; }
    operator const char *() const { return ""; }
    operator int&() { static int x; return x; }
    Conversions() try : value(0) {} catch (...) {}
    int value;
};

void (__cdecl calling_convention)() {}
void * operator new [] (unsigned long size) { return nullptr; }

struct Callbacks {
    operator std::function<void(int)>() const { return {}; }
    operator std::function<void(double)>() const { return {}; }
};
