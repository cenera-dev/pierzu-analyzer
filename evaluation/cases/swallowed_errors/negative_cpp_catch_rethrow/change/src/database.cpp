#include <stdexcept>
#include <string>

int open_table(const std::string& name);

int open_table_or_explain(const std::string& name) {
    try {
        return open_table(name);
    } catch (const std::exception& error) {
        throw std::runtime_error("cannot open table " + name + ": " + error.what());
    }
}
