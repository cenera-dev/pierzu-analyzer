#include <stdio.h>

// Entry point
int main(void) {
    int x = 3;

    /* a block
       comment */
    if (x > 2) {
        printf("big\n");  // trailing comment
    }
    return 0;
}