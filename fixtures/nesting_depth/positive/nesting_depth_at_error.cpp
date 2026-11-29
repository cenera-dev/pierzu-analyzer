// nesting_depth expected: poll_all = 6 -> Error (boundary: exactly at error 6).
// The try body and the catch body each add a level; `else if` does not.
// Finding line = the line of the deepest construct (the inner `if`).
#include <stdexcept>
#include <vector>

int poll_all(const std::vector<int>& jobs) {
    int done = 0;
    while (true) { // body depth 1
        for (int id : jobs) { // body depth 2
            try { // body depth 3
                if (id > 0) { // body depth 4
                    throw std::runtime_error("busy");
                } else if (id < -100) { // else if: body still depth 4
                    return done;
                }
            } catch (const std::exception&) { // body depth 3
                for (int i = 0; i < id; ++i) { // body depth 4
                    while (done < i) { // body depth 5
                        if (done % 2 == 0) { // body depth 6 <- deepest
                            ++done;
                        }
                        ++done;
                    }
                }
            }
        }
        break;
    }
    return done;
}
