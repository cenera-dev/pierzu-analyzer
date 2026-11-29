// parameter_count positive: a constructor with five parameters.
// Expected: Warning, value 5, unit Rect::Rect.
struct Rect {
    Rect(int x, int y, int w, int h, int z) : x_(x + y + w + h + z) {}
    int x_;
};
