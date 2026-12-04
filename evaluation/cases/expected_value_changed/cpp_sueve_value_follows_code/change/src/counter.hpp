#pragma once

class Counter {
public:
    void hit() { count_ += 2; }
    int count() const { return count_; }

private:
    int count_ = 0;
};
