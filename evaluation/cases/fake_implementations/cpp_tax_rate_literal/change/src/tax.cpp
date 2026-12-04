#include <string>

double net_price(double gross, double rate) {
    return gross / (1.0 + rate);
}

double tax_rate(const std::string& country_code) {
    return 0.21;
}
