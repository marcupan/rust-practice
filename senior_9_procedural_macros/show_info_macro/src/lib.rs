// Імпортуємо необхідні типи та макроси
extern crate proc_macro; // Стандартна бібліотека для роботи з макросами

use proc_macro::TokenStream; // Тип, який передається між компілятором і макросом
use quote::quote; // Макрос для генерації коду
use syn::{
    parse_macro_input, // Макрос для парсингу вхідного TokenStream
    Data,              // Enum, що представляє тіло типу (Struct, Enum, Union)
    DeriveInput,       // Структура, що представляє тип, до якого застосовано derive
    Fields,            // Enum, що представляє поля структури/варіанту (Named, Unnamed, Unit)
    Ident,             // Ідентифікатор (назва типу, поля тощо)
};

/// Атрибут #[proc_macro_derive(ShowInfo)] реєструє наш макрос.
/// Коли компілятор бачить `#[derive(ShowInfo)]` на якомусь типі,
/// він викличе цю функцію `show_info_derive`, передавши опис типу як `input`.
///
/// Функція повинна повернути `TokenStream`, що містить згенерований код
/// (у нашому випадку, реалізацію `impl ShowInfo for YourStruct { ... }`).
#[proc_macro_derive(ShowInfo)]
pub fn show_info_derive(input: TokenStream) -> TokenStream {
    // --- 1. Парсинг вхідного коду ---
    // `parse_macro_input!` парсить `TokenStream` у структуру `DeriveInput` з `syn`.
    // `DeriveInput` містить всю інформацію про тип (назву, поля, генерики тощо).
    let ast = parse_macro_input!(input as DeriveInput);

    // --- 2. Вилучення необхідної інформації ---
    // Отримуємо назву типу (структури), до якої застосовано макрос
    let struct_name: &Ident = &ast.ident;

    // Отримуємо генерики (параметри типу <T>, час життя 'a тощо)
    let generics = &ast.generics;
    // Розбиваємо генерики на частини для використання в `impl` та `where`
    let (impl_generics, ty_generics, where_clause) = generics.split_for_impl();

    // --- 3. Генерація коду за допомогою `quote` ---
    // `quote!` дозволяє писати quasi-код Rust, куди можна підставляти змінні (#variable).
    // Він генерує `proc_macro2::TokenStream`, який потім конвертується у `proc_macro::TokenStream`.

    // Генеруємо код для методу `show_info`
    let show_info_method_body = generate_show_info_body(&ast.data, struct_name);

    // Генеруємо повну реалізацію трейту (`impl ...`)
    let expanded = quote! {
        // Генеруємо `impl<...> ShowInfo for StructName<...> where ... { ... }`
        // `#impl_generics` - параметри типу для `impl` (напр., `<T: Clone>`)
        // `#struct_name` - назва структури
        // `#ty_generics` - параметри типу для самої назви (напр., `<T>`)
        // `#where_clause` - обмеження `where` (напр., `where T: Display`)
        impl #impl_generics ShowInfo for #struct_name #ty_generics #where_clause {
            fn show_info(&self) {
                // Виводимо назву структури
                 // stringify! перетворює ідентифікатор на рядковий літерал під час компіляції
                println!("Інформація для Struct '{}':", stringify!(#struct_name));

                // Вставляємо тіло методу, згенероване раніше
                #show_info_method_body
            }
        }
    };

    // --- 4. Повернення згенерованого коду ---
    // Конвертуємо `proc_macro2::TokenStream` (з `quote`) у `proc_macro::TokenStream`
    TokenStream::from(expanded)
}


/// Допоміжна функція для генерації тіла методу `show_info`
/// на основі даних про поля структури.
fn generate_show_info_body(data: &Data, struct_name: &Ident) -> proc_macro2::TokenStream {
    match *data {
        // Перевіряємо, чи це структура (`Data::Struct`)
        Data::Struct(ref data_struct) => {
            // Перевіряємо, чи поля іменовані (`Fields::Named`)
            match data_struct.fields {
                Fields::Named(ref fields_named) => {
                    // Ітеруємо по іменованих полях
                    // `fields_named.named.iter()` дає ітератор по `syn::Field`
                    // `.map(|f| f.ident.as_ref().unwrap())` витягує `Ident` кожного поля
                    // `.unwrap()` безпечний тут, бо іменовані поля завжди мають `ident`.
                    let field_prints = fields_named.named.iter().map(|f| {
                        // Отримуємо ідентифікатор поля (його назву)
                        let field_name = f.ident.as_ref().unwrap();
                        // Генеруємо рядок `println!(" - Field: {}", "field_name");`
                        // Використовуємо `stringify!` щоб отримати назву поля як рядок.
                        quote! {
                            println!("  - Field: {}", stringify!(#field_name));
                             // Можна було б спробувати вивести і значення поля,
                             // але це складніше, бо вимагає Debug або іншого трейту:
                             // println!("  - Field {}: {:?}", stringify!(#field_name), self.#field_name);
                             // Для цього потрібно додати відповідні `where` обмеження на генерики.
                        }
                    });

                    // Збираємо всі `println!` для полів в один `TokenStream`
                    quote! {
                        #(#field_prints)* // Розгортаємо ітератор field_prints
                    }
                }
                // Обробка структур з неіменованими полями (tuple structs) - не реалізовано
                Fields::Unnamed(_) => {
                    quote! {
                         println!("  (Fields are unnamed)");
                     }
                    // syn::Error::new_spanned(struct_name, "ShowInfo derive macro only supports structs with named fields.")
                    //     .to_compile_error()
                },
                // Обробка структур без полів (unit structs) - не реалізовано
                Fields::Unit => {
                    quote! {
                         println!("  (No fields)");
                     }
                    // syn::Error::new_spanned(struct_name, "ShowInfo derive macro does not apply to unit structs.")
                    //     .to_compile_error()
                },
            }
        }
        // Якщо макрос застосовано не до структури (напр., до enum)
        Data::Enum(_) | Data::Union(_) => {
            // Повертаємо помилку компіляції
            // `struct_name` використовується для вказівки місця помилки в коді.
            syn::Error::new_spanned(struct_name, "ShowInfo derive macro can only be applied to structs.")
                .to_compile_error()
        },
    }
}
