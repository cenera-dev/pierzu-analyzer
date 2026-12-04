// fake_implementations positive (C++): a member defined outside its class, in the file that declares the class.
// Expected: Info on line 9.

class Ticket {
public:
    int price(int age) const;
};

int Ticket::price(int age) const {
    return 0;
}
