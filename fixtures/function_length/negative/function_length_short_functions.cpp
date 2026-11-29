// function_length negative: short functions and body-less declarations. Expected: no finding.
int area(int w, int h);

int one() {
    return 1;
}

struct Rect {
    Rect() = default;
    int w = 0;
};
