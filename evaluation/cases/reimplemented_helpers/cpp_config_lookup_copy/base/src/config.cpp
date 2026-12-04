#include <map>
#include <optional>
#include <string>

std::optional<std::string> find_config_value(const std::map<std::string, std::string>& values,
                                             const std::string& key) {
    const auto found = values.find(key);
    if (found == values.end()) {
        return std::nullopt;
    }
    return found->second;
}
