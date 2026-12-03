// fake_implementations edge (C++): functions whose signature other code sets (the reading that reports less):
// a function in `extern "C"`, `main`, and methods of a class with a base class behind `#ifdef` or in a template.
// Expected: no findings.

extern "C" {
int on_event(void* context, int code) { return 0; }
}

struct Shape {
    virtual ~Shape() = default;
    virtual int corners(int side) const;
};

#define ROUND_SHAPES

struct Circle : Shape {
#ifdef ROUND_SHAPES
    int corners(int side) const { return 0; }
#endif
    template <typename T>
    T radius(const T& scale) const {
        return T{};
    }
};

int main(int argc, char** argv) { return 0; }
