#include <map>
#include <optional>
#include <string>

std::optional<std::string> lookup_setting(const std::map<std::string, std::string>& settings,
                                          const std::string& name) {
    const auto it = settings.find(name);
    if (it == settings.end() || it->second.empty()) {
        return std::nullopt;
    }
    return it->second;
}
