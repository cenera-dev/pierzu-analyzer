#include <map>
#include <string>

std::map<std::string, std::string> cache;

void remember(const std::string& key, const std::string& value) {
    cache[key] = value;
}
