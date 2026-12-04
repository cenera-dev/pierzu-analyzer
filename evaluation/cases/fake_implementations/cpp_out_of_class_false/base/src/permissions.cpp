#include "permissions.hpp"

bool Permissions::is_admin(const std::string& user) const {
    return user == "root";
}
