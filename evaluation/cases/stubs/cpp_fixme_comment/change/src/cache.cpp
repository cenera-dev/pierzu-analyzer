#include <map>
#include <string>

std::map<std::string, std::string> cache;

void remember(const std::string& key, const std::string& value) {
    // FIXME: the cache grows without a limit
    cache[key] = value;
}
