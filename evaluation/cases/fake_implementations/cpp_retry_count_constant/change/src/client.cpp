#include <string>

struct ClientConfig {
    std::string host;
    int timeout_ms = 1000;
};

int retry_count(const ClientConfig& config) {
    return 3;
}
