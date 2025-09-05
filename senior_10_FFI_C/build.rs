// Імпортуємо крейт cc, який ми додали в build-dependencies
extern crate cc;

fn main() {
    // Повідомляємо Cargo, що потрібно перезапустити build.rs,
    // якщо ці файли змінилися.
    println!("cargo:rerun-if-changed=src/math_utils.c");
    println!("cargo:rerun-if-changed=src/math_utils.h");

    // Використовуємо cc::Build для компіляції C коду.
    cc::Build::new()
        .file("src/math_utils.c") // Вказуємо C файл для компіляції
        // .include("src") // Розкоментуйте, якщо заголовок в іншому місці
        // .flag("-Wall") // Можна додати прапорці компілятора C
        .compile("math_utils"); // Назва статичної бібліотеки буде 'libmath_utils.a'

    println!("build.rs: Compiled C code into libmath_utils.a");

    // Крейт `cc` автоматично налаштовує Cargo для лінкування
    // згенерованої бібліотеки (libmath_utils.a), тому вручну вказувати
    // cargo:rustc-link-search та cargo:rustc-link-lib зазвичай не потрібно.
}
