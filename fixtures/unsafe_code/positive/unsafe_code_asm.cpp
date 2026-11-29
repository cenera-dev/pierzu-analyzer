// unsafe_code positive: inline `asm` statements are Warnings.
// Expected: Warning on lines 4 and 5, unit spin.
void spin() {
    asm volatile("pause");
    __asm__("nop");
}
