#include <string>

std::string widget_title(int kind) {
    return kind == 0 ? "Notes" : "Calendar";
}
