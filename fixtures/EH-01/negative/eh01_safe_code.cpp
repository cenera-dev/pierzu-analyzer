// EH-01 negative: ordinary code without casts or asm. Expected: no finding.
int add(int a, int b) {
    return a + b;
}

double scale(double x) {
    return x * 2.0;
}
