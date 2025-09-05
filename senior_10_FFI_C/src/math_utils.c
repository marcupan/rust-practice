#include "math_utils.h" // Підключаємо наш заголовок
#include <stdio.h>      // Для printf

int add_integers(int a, int b) {
    // Просто повертаємо суму
    return a + b;
}

void print_message(const char* msg) {
    // Перевіряємо на NULL для безпеки
    if (msg != NULL) {
        // Використовуємо printf з C
        printf("C Library says: %s\n", msg);
    } else {
        printf("C Library received a NULL message.\n");
    }
    // Переконуємося, що вивід з'явиться одразу (важливо при FFI)
    fflush(stdout);
}
