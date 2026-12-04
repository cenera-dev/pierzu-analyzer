#include "permissions.hpp"

bool Permissions::is_admin(const std::string& user) const {
    return user == "root";
}

bool Permissions::can_delete(const std::string& user, const std::string& path) const {
    return false;
}
