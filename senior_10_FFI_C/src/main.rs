// Використовуємо стандартні типи Rust, які мають стабільний C ABI,
// або типи з `std::os::raw` для більшої явності.
use std::os::raw::{c_char, c_int};

// Імпортуємо типи для безпечної роботи з C-рядками
use std::ffi::{CStr, CString}; // CString - для створення, CStr - для читання
use std::ptr; // Для ptr::null()

// --- Оголошення C функцій (FFI Bindings) ---
// Блок `extern "C"` вказує Rust, що ці функції використовують C ABI (Application Binary Interface),
// стандартний спосіб виклику функцій між різними мовами/компіляторами.
// Rust не компілює цей блок, він лише описує сигнатури зовнішніх функцій.
extern "C" {
    // Сигнатура повинна точно відповідати сигнатурі в C (math_utils.h)
    // Використовуємо c_int, що відповідає C `int` на більшості платформ.
    fn add_integers(a: c_int, b: c_int) -> c_int;

    // `const char*` в C відповідає `*const c_char` в Rust FFI.
    fn print_message(msg: *const c_char);
}
// Атрибут `#[link(name = "math_utils", kind = "static")]` тут не потрібен,
// оскільки build.rs та крейт `cc` вже налаштували лінкування для Cargo.

fn main() {
    let num1: c_int = 5;
    let num2: c_int = 8;

    // --- Виклик `add_integers` ---
    // Виклики зовнішніх C функцій вважаються `unsafe`, оскільки компілятор Rust
    // не може гарантувати їх безпеку (напр., щодо пам'яті, потоків, паніки).
    // Тому їх потрібно обгортати в блок `unsafe`.
    let sum_result: c_int = unsafe {
        // Викликаємо C функцію
        add_integers(num1, num2)
    };
    println!("[Rust] Виклик add_integers({}, {})...", num1, num2);
    println!("[Rust] Результат з C: {}", sum_result);
    println!("---");

    // --- Виклик `print_message` з валідним рядком ---
    let rust_string = "Привіт з Rust до C!";

    // Перетворюємо Rust рядок (&str або String) на C-сумісний рядок.
    // `CString::new` створює буфер у пам'яті, що містить UTF-8 дані рядка
    // і додає нульовий байт (`\0`) в кінці, як того вимагає C.
    // Ця операція може зазнати невдачі, якщо рядок Rust містить нульові байти всередині.
    match CString::new(rust_string) {
        Ok(c_string) => {
            println!("[Rust] Виклик print_message(\"{}\")...", rust_string);
            unsafe {
                // `c_string.as_ptr()` повертає `*const c_char`, який можна передати в C.
                // Важливо: `c_string` має існувати (бути в області видимості), поки
                // C функція використовує вказівник `c_string.as_ptr()`!
                // У цьому випадку це гарантовано, бо виклик відбувається одразу.
                print_message(c_string.as_ptr());
            }
            println!("[Rust] Повернулися з print_message.");
        }
        Err(e) => {
            eprintln!("[Rust] Помилка створення CString: {}", e);
        }
    }
    println!("---");

    // --- Виклик `print_message` з NULL ---
    println!("[Rust] Виклик print_message(NULL)...");
    unsafe {
        // Передаємо нульовий вказівник
        print_message(ptr::null());
    }
    println!("[Rust] Повернулися з print_message (NULL call).");
    println!("---");

    println!("[Rust] Приклад FFI завершено.");
}

// --- Приклад читання C-рядка (якщо б C функція його повертала) ---
/*
extern "C" {
    fn get_message() -> *const c_char; // Припустимо, є така C функція
}

fn read_c_string_example() {
    let c_ptr: *const c_char = unsafe { get_message() };
    if c_ptr.is_null() {
        println!("[Rust] C функція повернула NULL.");
        return;
    }

    // Створюємо безпечний Rust зріз (&CStr) з C-вказівника.
    // Це `unsafe`, бо Rust не знає, чи вказівник валідний і вказує на null-terminated рядок.
    let c_str: &CStr = unsafe { CStr::from_ptr(c_ptr) };

    // Намагаємося конвертувати C-рядок (який може бути не UTF-8) у Rust рядок (&str).
    match c_str.to_str() {
        Ok(rust_str) => println!("[Rust] Отримано з C: {}", rust_str),
        Err(e) => eprintln!("[Rust] Не вдалося конвертувати C-рядок в UTF-8: {}", e),
    }
    // Важливо: Не забудьте про правила володіння пам'яттю для рядка, повернутого з C!
    // Якщо C виділило пам'ять, Rust (або C) має її звільнити відповідною функцією.
}
*/
