// nesting_depth expected: codec::Decoder::run = 5 -> Warning (above warn 4, below error 6).
// switch bodies, lambdas and do-while bodies each add a level.
// Finding line = the line of the deepest construct (the `do`).
#include <vector>

namespace codec {
class Decoder {
public:
    int run(const std::vector<int>& buf) {
        int n = 0;
        for (int b : buf) { // body depth 1
            switch (b) { // body depth 2
            case 0:
                break;
            default:
                if (b > 10) { // body depth 3
                    auto f = [&n](int x) { // lambda body depth 4
                        do { // body depth 5 <- deepest
                            n += x;
                        } while (--x > 0);
                    };
                    f(b);
                }
            }
        }
        return n;
    }
};
}  // namespace codec
