// IN-01 negative (C++): marker words are case-sensitive and need word boundaries, and a matching
// string literal outside a `throw` is not a stub.
// Expected: no findings.
#include <string>

std::string plan(int n) {
    // todo: lower case is not a marker
    // Fixme is mixed case
    // TODOS and TODOLIST are longer words
    /* MYHACK, HACKATHON and XXXL are not whole words either */
    std::string note = "not implemented";
    return n > 0 ? note : std::string("TODO");
}
