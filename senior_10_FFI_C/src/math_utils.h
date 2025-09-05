#ifndef MATH_UTILS_H
#define MATH_UTILS_H

#include <stddef.h> // Для NULL (хоча <stdio.h> теж його надає)

/*
 * Додає два цілих числа.
 * @param a Перше число.
 * @param b Друге число.
 * @return Сума a та b.
 */
int add_integers(int a, int b);

/*
 * Друкує повідомлення (null-terminated string) у стандартний вивід.
 * @param msg Рядок для друку.
 */
void print_message(const char* msg);

#endif // MATH_UTILS_H
