#include <locale>
#include <stdexcept>
#include <string>

std::string default_locale() {
    return "en_US";
}

std::string system_locale() {
    try {
        return std::locale("").name();
    } catch (const std::runtime_error&) {
        // The C runtime has no locale set: use the default.
        return default_locale();
    }
}
