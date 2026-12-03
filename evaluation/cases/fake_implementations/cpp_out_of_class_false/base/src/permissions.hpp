#pragma once

#include <string>

class Permissions {
public:
    bool is_admin(const std::string& user) const;
    bool can_delete(const std::string& user, const std::string& path) const;
};
