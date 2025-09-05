use std::fmt::Write; // Дозволяє використовувати write! макрос для String

/// Головна функція для парсингу Markdown тексту в HTML.
///
/// # Аргументи
/// * `markdown` - Рядковий зріз (`&str`), що містить Markdown текст.
///
/// # Повертає
/// * `String` - Рядок, що містить згенерований HTML.
///
/// # Підтримуваний синтаксис (базовий):
/// * Заголовки: `# H1`, `## H2`, ... `###### H6` (мають бути на початку рядка)
/// * Параграфи: Звичайні рядки тексту. Порожні рядки розділяють параграфи.
/// * Напівжирний: `**текст**`
/// * Курсив: `*текст*` (зверніть увагу: для простоти використовуємо лише одинарні зірочки)
fn parse_markdown(markdown: &str) -> String {
    let mut html_output = String::new(); // Буфер для фінального HTML
    let mut paragraph_buffer = String::new(); // Буфер для поточного параграфа

    // Ітеруємо по рядках вхідного Markdown тексту
    for line in markdown.lines() {
        // --- Обробка Заголовків ---
        if line.starts_with('#') {
            // Якщо буфер параграфа не порожній, завершуємо попередній параграф
            close_paragraph_if_needed(&mut paragraph_buffer, &mut html_output);

            // Визначаємо рівень заголовка
            let mut level = 0;
            for char in line.chars() {
                if char == '#' {
                    level += 1;
                } else {
                    break; // Зупиняємось на першому символі, що не є '#'
                }
            }

            // Перевіряємо, чи рівень заголовка допустимий (1-6)
            if level > 0 && level <= 6 {
                // Видаляємо символи '#' та пробіл на початку
                let heading_text = line[level..].trim_start();
                // Парсимо вбудовані стилі (жирний, курсив) всередині тексту заголовка
                let inline_html = parse_inline(heading_text);
                // Додаємо HTML тег заголовка до вихідного буфера
                writeln!(html_output, "<h{}>{}</h{}>", level, inline_html, level)
                    .expect("Не вдалося записати заголовок в HTML"); // Панікуємо при помилці запису
            } else {
                // Якщо рівень неправильний або це просто рядок, що починається з #,
                // обробляємо його як звичайний текст параграфа
                paragraph_buffer.push_str(line);
                paragraph_buffer.push(' '); // Додаємо пробіл між рядками в параграфі
            }

        // --- Обробка Порожніх Рядків ---
        } else if line.trim().is_empty() {
            // Порожній рядок завершує поточний параграф
            close_paragraph_if_needed(&mut paragraph_buffer, &mut html_output);

        // --- Обробка Рядків Параграфа ---
        } else {
            // Якщо це не заголовок і не порожній рядок, додаємо його до буфера параграфа
            paragraph_buffer.push_str(line.trim()); // trim() тут може бути опціональним
            paragraph_buffer.push(' '); // Додаємо пробіл в кінці рядка для об'єднання
        }
    }

    // --- Завершення останнього параграфа ---
    // Після завершення циклу, якщо в буфері параграфа ще щось є,
    // потрібно закрити останній параграф.
    close_paragraph_if_needed(&mut paragraph_buffer, &mut html_output);

    // Повертаємо згенерований HTML
    html_output
}

/// Допоміжна функція для закриття тегу `<p>`, якщо буфер параграфа не порожній.
fn close_paragraph_if_needed(paragraph_buffer: &mut String, html_output: &mut String) {
    if !paragraph_buffer.is_empty() {
        // Парсимо вбудовані стилі перед закриттям параграфа
        let inline_html = parse_inline(paragraph_buffer.trim_end()); // trim_end() видаляє зайвий пробіл в кінці
                                                                     // Додаємо тег параграфа з вмістом до основного HTML буфера
        writeln!(html_output, "<p>{}</p>", inline_html)
            .expect("Не вдалося записати параграф в HTML");
        // Очищаємо буфер параграфа для наступного
        paragraph_buffer.clear();
    }
}

/// Функція для парсингу вбудованих стилів (жирний `**`, курсив `*`).
///
/// УВАГА: Це дуже спрощена реалізація! Вона не обробляє вкладеність,
/// екранування та багато інших складних випадків реального Markdown.
/// Працює послідовно: спочатку замінює `**`, потім `*`.
fn parse_inline(text: &str) -> String {
    let mut result = text.to_string();

    // --- Обробка напівжирного (`**`) ---
    // Простий підхід з пошуком пар `**`. Не обробляє вкладеність.
    while let (Some(start), Some(end)) = (result.find("**"), result.rfind("**")) {
        if start < end {
            // Переконуємось, що знайшли пару
            // Використовуємо `split_at` для ефективності
            let (before, rest) = result.split_at(start);
            let (middle_with_marker, after_marker) = rest.split_at(end - start);
            let middle_text = middle_with_marker.trim_start_matches("**"); // Видаляємо початкові **

            // Видаляємо кінцеві ** з `after_marker` - це трохи незграбно, краще було б знайти індекс кінцевих **
            // Для простоти, замінимо в `middle_with_marker` і потім зберемо рядок
            if let Some(inner_end) = middle_text.find("**") {
                let (inner_text, _) = middle_text.split_at(inner_end);
                // Формуємо новий рядок: частина до `**` + тег + текст + тег + частина після `**`
                let (after_start_marker, _) = after_marker.split_at(2); // Пропускаємо **
                result = format!(
                    "{}<strong>{}</strong>{}",
                    before,
                    inner_text.trim(),
                    after_start_marker
                );
                // Якщо треба обробити решту рядка після `**`
                // result = format!("{}<strong>{}</strong>{}", before, inner_text, after);
            } else {
                // Якщо немає другої пари **, виходимо, щоб уникнути нескінченного циклу
                break;
            }

            // Цей простий replace не дуже надійний для складних випадків
            // result = result.replacen("**", "<strong>", 1);
            // result = result.replacen("**", "</strong>", 1);
        } else {
            break; // Якщо маркери не утворюють пару
        }

        // Простий, але не дуже надійний підхід:
        // Знаходимо перший "**", потім наступний "**"
        // if let Some(start_bold) = result.find("**") {
        //     if let Some(end_bold) = result[start_bold + 2..].find("**") {
        //         let end_bold_abs = start_bold + 2 + end_bold;
        //         let inner_text = &result[start_bold + 2..end_bold_abs];
        //         result = format!("{}<strong>{}</strong>{}",
        //                          &result[..start_bold],
        //                          inner_text,
        //                          &result[end_bold_abs + 2..]);
        //     } else {
        //         break; // Немає закриваючого маркера
        //     }
        // } else {
        //     break; // Немає відкриваючого маркера
        // }
    }

    // // --- Обробка курсиву (`*`) ---
    // // Аналогічний простий підхід для курсиву.
    // // Важливо: цей код не буде працювати коректно, якщо `*` є всередині `<strong>` тегів,
    // // бо ми обробляємо їх послідовно.
    let mut final_result = String::new();
    let mut chars = result.chars().peekable();
    let mut in_italic = false;

    while let Some(c) = chars.next() {
        if c == '*' && !in_italic {
            if let Some(&'*') = chars.peek() {
                // Перевіряємо, чи це не частина **
                final_result.push('*'); // Якщо це **, просто додаємо перший *
                continue; // Наступна ітерація обробить другий *
            }
            // Знайшли початок курсиву
            final_result.push_str("<em>");
            in_italic = true;
        } else if c == '*' && in_italic {
            if let Some(&'*') = chars.peek() {
                // Перевіряємо, чи це не частина **
                final_result.push('*'); // Якщо це **, просто додаємо перший *
                continue;
            }
            // Знайшли кінець курсиву
            final_result.push_str("</em>");
            in_italic = false;
        } else {
            final_result.push(c);
        }
    }
    // Якщо тег курсиву не було закрито, треба його "закрити" або видалити
    if in_italic {
        // Можна або видалити останній відкритий <em>, або залишити як є (невалідно)
        // Для простоти, видалимо останній <em>
        if let Some(pos) = final_result.rfind("<em>") {
            final_result.replace_range(pos..pos + 4, "*"); // Замінюємо тег назад на *
        }
    }

    // Простіша заміна (менш надійна):
    // result = result.replace("**", "<strong>"); // Неправильно, бо не знає де початок/кінець
    // result = result.replace("*", "<em>"); // Також неправильно

    // Повертаємо рядок з обробленими стилями
    final_result // повертаємо результат обробки курсиву
}

// Приклад використання парсера
fn main() {
    let markdown_input = r#"
# Головний Заголовок

Це перший параграф тексту.
Він складається з декількох рядків.

## Підзаголовок

Цей параграф містить *курсивний текст* та **напівжирний текст**.
Можна *комбінувати* їх **разом**, але ця *проста версія* **може** не обробити це **ідеально**.

Ось ще один параграф.

###### Заголовок рівня 6

Текст після останнього заголовка. **Жирний** в кінці.
*Курсив* на початку.
"#;

    let html_output = parse_markdown(markdown_input);

    println!("--- Markdown Input ---");
    println!("{}", markdown_input);
    println!("\n--- HTML Output ---");
    println!("{}", html_output);
}
