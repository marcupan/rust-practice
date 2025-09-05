// --- 1. Імпортуємо сам derive макрос ---
// Важливо: Імпортуємо ім'я, вказане в `#[proc_macro_derive(ShowInfo)]`
use show_info_macro::ShowInfo;

// --- 2. Визначаємо трейт, який макрос буде реалізовувати ---
// Трейт має бути визначений або імпортований там, де використовується derive.
// Сам макрос лише генерує `impl YourTrait for YourStruct { ... }`
trait ShowInfo {
    fn show_info(&self);
}

// --- 3. Визначаємо структуру і застосовуємо макрос ---
#[derive(ShowInfo)] // Ось тут магія!
struct Point {
    x: i32,
    y: f64,
    label: String,
}

// --- Приклад з генериками ---
#[derive(ShowInfo)]
struct Container<T> {
    id: u32,
    content: T,
    description: &'static str,
}


fn main() {
    // --- 4. Використовуємо згенерований метод ---
    let p1 = Point {
        x: 10,
        y: 25.5,
        label: "Origin".to_string(),
    };

    let container = Container {
        id: 123,
        content: p1, // Використаємо Point як T
        description: "Generic container example",
    };

    println!("--- Calling show_info for Point ---");
    // Компілятор згенерував реалізацію трейту ShowInfo для Point,
    // тому ми можемо викликати метод show_info()
    container.content.show_info(); // Викликаємо show_info для поля content (яке є Point)

    println!("\n--- Calling show_info for Container<Point> ---");
    container.show_info();
}
