#pragma once

#include <string>

class Session {
public:
    explicit Session(std::string user) : user_(std::move(user)) {}
    const std::string& user() const { return user_; }

private:
    std::string user_;
};
