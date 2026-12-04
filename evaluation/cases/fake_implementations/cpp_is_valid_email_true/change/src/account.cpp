#include <string>

struct Account {
    std::string email;
    int balance = 0;
};

bool is_valid_email(const std::string& email) { return true; }
