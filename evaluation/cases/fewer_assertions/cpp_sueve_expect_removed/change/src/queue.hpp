#pragma once

#include <deque>

class Queue {
public:
    void push(int value) { items_.push_back(value); }
    int pop() {
        int value = items_.front();
        items_.pop_front();
        return value;
    }
    bool empty() const { return items_.size() == 0; }

private:
    std::deque<int> items_;
};
