#include <string>

double net_price(double gross, double rate) {
    return gross / (1.0 + rate);
}
