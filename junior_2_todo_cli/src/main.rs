use serde::{Deserialize, Serialize}; // Трейт для серіалізації/десеріалізації
use std::env; // Для доступу до аргументів командного рядка
use std::fmt;
use std::fs::{File, OpenOptions}; // Для роботи з файлами (створення, відкриття)
use std::io::{self, BufReader, BufWriter, Write}; // Для буферизованого читання/запису та роботи з позицією у файлі
use std::process; // Для виходу з програми // Для реалізації кастомного виводу (Display)

// Визначаємо шлях до файлу, де будуть зберігатися завдання
const SAVE_FILE_PATH: &str = "tasks.json";

// Структура для представлення одного завдання
// `derive(Serialize, Deserialize)` автоматично реалізує можливість
// перетворення цієї структури в/з JSON формату.
// `derive(Debug)` дозволяє виводити структуру в консоль для дебагу (не використовується прямо тут, але корисно)
// `derive(Clone)` дозволяє створювати копії Task, що може бути зручно
#[derive(Serialize, Deserialize, Debug, Clone)]
struct Task {
    description: String, // Опис завдання
    completed: bool,     // Статус (виконано чи ні)
}

// Реалізація трейту `Display` для `Task`, щоб гарно виводити завдання в консоль.
impl fmt::Display for Task {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Виводимо [x] якщо завдання виконано, [ ] якщо ні
        let status = if self.completed { "[x]" } else { "[ ]" };
        // Пишемо форматований рядок у вихідний потік `f`
        write!(f, "{} {}", status, self.description)
    }
}

// Тип для спрощення обробки помилок. `Box<dyn std::error::Error>` може містити будь-яку помилку.
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    // Отримуємо аргументи командного рядка у вигляді вектора рядків
    // `env::args()` повертає ітератор, `collect()` збирає його в Vec<String>
    let args: Vec<String> = env::args().collect();

    // Завантажуємо список завдань з файлу
    let mut tasks = load_tasks()?;

    // Перевіряємо, чи є хоча б два аргументи (назва програми + команда)
    if args.len() < 2 {
        // Якщо аргументів недостатньо, виводимо інструкцію та список завдань
        print_usage();
        list_tasks(&tasks);
        // Виходимо з програми з кодом помилки 1
        process::exit(1);
    }

    // Беремо команду (другий аргумент, індекс 1)
    let command = &args[1];

    // Виконуємо дію в залежності від команди
    match command.as_str() {
        "add" => {
            // Перевіряємо, чи є текст завдання (третій аргумент і далі)
            if args.len() < 3 {
                eprintln!("Помилка: Не вказано опис завдання для команди 'add'.");
                print_usage();
                process::exit(1);
            }
            // Об'єднуємо всі наступні аргументи в один рядок опису
            let description = args[2..].join(" ");
            add_task(&mut tasks, description);
            println!("Завдання додано.");
            save_tasks(&tasks)?; // Зберігаємо зміни
            list_tasks(&tasks); // Показуємо оновлений список
        }
        "list" => {
            list_tasks(&tasks);
        }
        "done" => {
            // Перевіряємо, чи вказано номер завдання
            if args.len() < 3 {
                eprintln!("Помилка: Не вказано номер завдання для команди 'done'.");
                print_usage();
                process::exit(1);
            }
            // Намагаємося перетворити третій аргумент на число (індекс)
            match args[2].parse::<usize>() {
                Ok(index) => {
                    // Перевіряємо та позначаємо завдання як виконане
                    if mark_task_done(&mut tasks, index) {
                        println!("Завдання {} позначено як виконане.", index);
                        save_tasks(&tasks)?; // Зберігаємо зміни
                        list_tasks(&tasks); // Показуємо оновлений список
                    } else {
                        // Якщо індекс недійсний
                        eprintln!("Помилка: Неправильний номер завдання: {}.", index);
                        list_tasks(&tasks); // Все одно показуємо список
                        process::exit(1);
                    }
                }
                Err(_) => {
                    // Якщо не вдалося перетворити на число
                    eprintln!(
                        "Помилка: Неправильний номер завдання '{}'. Введіть число.",
                        args[2]
                    );
                    print_usage();
                    process::exit(1);
                }
            }
        }
        "remove" | "rm" => {
            // Дозволяємо використовувати "rm" як скорочення
            if args.len() < 3 {
                eprintln!("Помилка: Не вказано номер завдання для команди 'remove'.");
                print_usage();
                process::exit(1);
            }
            match args[2].parse::<usize>() {
                Ok(index) => {
                    if remove_task(&mut tasks, index) {
                        println!("Завдання {} видалено.", index);
                        save_tasks(&tasks)?;
                        list_tasks(&tasks);
                    } else {
                        eprintln!("Помилка: Неправильний номер завдання: {}.", index);
                        list_tasks(&tasks);
                        process::exit(1);
                    }
                }
                Err(_) => {
                    eprintln!(
                        "Помилка: Неправильний номер завдання '{}'. Введіть число.",
                        args[2]
                    );
                    print_usage();
                    process::exit(1);
                }
            }
        }
        // Якщо команда невідома
        _ => {
            eprintln!("Помилка: Невідома команда '{}'.", command);
            print_usage();
            list_tasks(&tasks);
            process::exit(1);
        }
    }

    // Якщо все пройшло добре, повертаємо Ok
    Ok(())
}

// Функція для виведення інструкції з використання
fn print_usage() {
    println!("\nВикористання:");
    println!("  todo_cli add \"<опис завдання>\"  - Додати нове завдання");
    println!("  todo_cli list                      - Показати всі завдання");
    println!("  todo_cli done <номер>              - Позначити завдання як виконане");
    println!("  todo_cli remove <номер>            - Видалити завдання (або rm <номер>)");
    println!("\nПоточні завдання:"); // Додано заголовок перед списком при виводі usage
}

// Функція для додавання нового завдання
fn add_task(tasks: &mut Vec<Task>, description: String) {
    // Створюємо нове завдання
    let task = Task {
        description,
        completed: false, // Нові завдання завжди не виконані
    };
    // Додаємо його до вектора завдань
    tasks.push(task);
}

// Функція для виведення списку завдань
fn list_tasks(tasks: &[Task]) {
    if tasks.is_empty() {
        println!("Список завдань порожній.");
    } else {
        // Ітеруємо по завданнях разом з їх індексами (починаючи з 1)
        for (index, task) in tasks.iter().enumerate() {
            // Виводимо номер завдання (індекс + 1) та саме завдання (використовуючи `Display`)
            println!("{}: {}", index + 1, task);
        }
    }
    println!("---"); // Роздільник для кращої читабельності
}

// Функція для позначення завдання як виконаного
// Приймає мутабельне посилання на вектор завдань та індекс (1-based)
// Повертає true, якщо завдання успішно позначено, false - якщо індекс неправильний
fn mark_task_done(tasks: &mut Vec<Task>, index: usize) -> bool {
    // Перевіряємо, чи індекс дійсний (від 1 до кількості завдань)
    if index > 0 && index <= tasks.len() {
        // Отримуємо мутабельне посилання на завдання за індексом (index - 1, бо індексація з 0)
        // `get_mut` повертає `Option<&mut Task>`, тому використовуємо `if let Some`
        if let Some(task) = tasks.get_mut(index - 1) {
            // Якщо завдання ще не виконане, позначаємо його
            if !task.completed {
                task.completed = true;
                return true; // Успіх
            } else {
                println!("Завдання {} вже було виконано.", index);
                return true; // Вважаємо успіхом, бо воно вже виконане
            }
        }
    }
    false // Індекс недійсний
}

// Функція для видалення завдання
// Приймає мутабельне посилання на вектор завдань та індекс (1-based)
// Повертає true, якщо завдання успішно видалено, false - якщо індекс неправильний
fn remove_task(tasks: &mut Vec<Task>, index: usize) -> bool {
    if index > 0 && index <= tasks.len() {
        // Видаляємо елемент за індексом (index - 1)
        tasks.remove(index - 1);
        return true; // Успіх
    }
    false // Індекс недійсний
}

// Функція для завантаження завдань з файлу JSON
fn load_tasks() -> Result<Vec<Task>> {
    // Намагаємося відкрити файл для читання
    match File::open(SAVE_FILE_PATH) {
        Ok(file) => {
            // Якщо файл існує і успішно відкрився
            let reader = BufReader::new(file); // Використовуємо буфер для ефективності
                                               // Намагаємося десеріалізувати JSON з файлу у Vec<Task>
            match serde_json::from_reader(reader) {
                Ok(tasks) => Ok(tasks), // Повертаємо вектор завдань
                Err(e) => {
                    // Якщо файл існує, але має неправильний формат JSON або порожній
                    if e.is_eof() {
                        // EOF (End Of File) може статися, якщо файл порожній. Це нормально при першому запуску.
                        Ok(Vec::new()) // Повертаємо порожній вектор
                    } else {
                        // Інша помилка парсингу JSON
                        eprintln!("Попередження: Не вдалося прочитати дані з '{}'. Файл може бути пошкоджено. Створюємо новий список.", SAVE_FILE_PATH);
                        eprintln!("Деталі помилки: {}", e);
                        Ok(Vec::new()) // Повертаємо порожній вектор, щоб не втратити дані при збереженні
                    }
                }
            }
        }
        Err(ref e) if e.kind() == io::ErrorKind::NotFound => {
            // Якщо файл не знайдено (скоріш за все, перший запуск)
            Ok(Vec::new()) // Повертаємо порожній вектор
        }
        Err(e) => {
            // Якщо сталася інша помилка при відкритті файлу
            Err(Box::new(e)) // Повертаємо помилку
        }
    }
}

// Функція для збереження завдань у файл JSON
fn save_tasks(tasks: &[Task]) -> Result<()> {
    // Відкриваємо файл для запису.
    // `create(true)`: створить файл, якщо його немає.
    // `write(true)`: дозволить запис.
    // `truncate(true)`: очистить файл перед записом (перезапис).
    let file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true) // Очищаємо файл перед записом нових даних
        .open(SAVE_FILE_PATH)?;

    let mut writer = BufWriter::new(file); // Буферизований запис

    // Серіалізуємо вектор завдань у JSON і записуємо в буфер
    // `to_writer_pretty` робить JSON більш читабельним (з відступами)
    serde_json::to_writer_pretty(&mut writer, tasks)?;

    // Переконуємося, що всі дані з буфера записані у файл
    writer.flush()?;

    Ok(()) // Все добре
}
