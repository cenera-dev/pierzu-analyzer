#pragma once

struct Shape {
    virtual ~Shape() = default;
    virtual int corners(int side_length) const = 0;
};

struct Circle : Shape {
    int corners(int side_length) const override { return 0; }
};
