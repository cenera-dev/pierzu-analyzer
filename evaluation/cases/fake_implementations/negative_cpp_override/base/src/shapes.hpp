#pragma once

struct Shape {
    virtual ~Shape() = default;
    virtual int corners(int side_length) const = 0;
};
