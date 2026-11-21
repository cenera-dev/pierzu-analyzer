#include <stdio.h>
int add(int a, int b) {
    return a + b;
}

static char *dup(const char *s) {
    return 0;
}

char **split(const char *s) {
    return 0;
}

#ifdef DEBUG
void debug_log(const char *msg) {
    printf("%s\n", msg);
}
#endif