// fake_implementations edge (C++): a second class `arcade::ui::Clock`, as a platform header can declare it. With two
// classes of that name, `Clock::tick` is not reported (the reading that reports less).
// Expected: no findings.
#pragma once

namespace arcade::ui {

class Clock {
public:
    virtual ~Clock() = default;
    virtual int tick(int step);
};

}  // namespace arcade::ui
