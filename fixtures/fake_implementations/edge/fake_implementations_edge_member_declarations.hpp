// fake_implementations edge (C++): the classes of the members that
// `fake_implementations_edge_member_defined_outside.cpp` defines outside them.
// Expected: no findings.
#pragma once

namespace arcade::ui {

struct Widget {
    virtual ~Widget() = default;
    virtual int height(int scale) const;
};

class Button : public Widget {
public:
    int height(int scale) const;
};

class Label {
public:
    virtual ~Label() = default;
    virtual int size(int width) const;
    int size(int width, int lines) const;
    virtual int lines(int count) const;
};

class Clock {
public:
    int tick(int step);
};

}  // namespace arcade::ui

namespace arcade::tools {

int width(int text);

}  // namespace arcade::tools
