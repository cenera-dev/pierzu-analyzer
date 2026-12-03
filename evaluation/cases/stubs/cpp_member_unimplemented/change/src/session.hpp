#pragma once

#include <stdexcept>
#include <string>

class Session {
public:
    explicit Session(std::string user) : user_(std::move(user)) {}
    const std::string& user() const { return user_; }

    void refresh_token() {
        throw std::runtime_error("refresh_token: unimplemented");
    }

private:
    std::string user_;
};
