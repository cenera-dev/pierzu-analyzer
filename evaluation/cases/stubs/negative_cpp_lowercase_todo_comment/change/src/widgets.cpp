#include <string>

// The todo widget shows the open items first.
std::string widget_title(int kind) {
    if (kind == 2) {
        return "Tasks";
    }
    return kind == 0 ? "Notes" : "Calendar";
}
