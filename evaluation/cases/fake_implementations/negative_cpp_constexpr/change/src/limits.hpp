#pragma once

#include <cstddef>

constexpr std::size_t max_batch(std::size_t requested) {
    return 64;
}
