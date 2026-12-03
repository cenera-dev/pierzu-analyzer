#include <string>

struct Request {
    std::string path;
};

int handle_ping(const Request&) {
    return 200;
}
