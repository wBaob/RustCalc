use jiff::civil::{Date, Weekday};
use std::cell::Cell;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    #[default]
    System,
    #[cfg(test)]
    English,
    #[cfg(test)]
    Russian,
}

#[cfg(windows)]
fn windows_russian() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // The low ten bits of LANGID identify the primary display language.
    // SAFETY: This Win32 query takes no arguments and returns a value by copy.
    (unsafe { GetUserDefaultUILanguage() } & 0x03ff) == 0x19
}

#[cfg(not(windows))]
fn windows_russian() -> bool {
    false
}

thread_local! {
    static RUSSIAN: Cell<bool> = const { Cell::new(false) };
}

pub fn russian() -> bool {
    RUSSIAN.get()
}

impl Language {
    pub fn activate(self) {
        RUSSIAN.set(match self {
            Self::System => windows_russian(),
            #[cfg(test)]
            Self::Russian => true,
            #[cfg(test)]
            Self::English => false,
        });
    }
}

/// The character between groups of three integer digits.
pub fn group_separator() -> char {
    if russian() { '\u{a0}' } else { ',' }
}

pub fn decimal(text: &str) -> String {
    if russian() {
        text.replace('.', ",")
    } else {
        text.to_owned()
    }
}

pub fn tr(text: &str) -> &str {
    if !russian() {
        return text;
    }
    // Unit labels from the en-US and ru-RU resources of Microsoft Calculator (MIT).
    match text {
        "  Calculator" => "  Калькулятор",
        "  Converter" => "  Преобразователь",
        "+ Add expression" => "+ Добавить выражение",
        "." => ",",
        "About" => "О приложении",
        "Absolute value" => "Модуль",
        "Acres" => "Акры",
        "Add" => "Прибавить",
        "Add or subtract days" => "Прибавить или вычесть дни",
        "Add to memory" => "Прибавить к памяти",
        "Angle" => "Угол",
        "Angstroms" => "Ангстремы",
        "App theme" => "Тема приложения",
        "Appearance" => "Внешний вид",
        "Area" => "Площадь",
        "Arithmetic shift" => "Арифметический сдвиг",
        "Atmospheres" => "Атмосферы",
        "BTUs/minute" => "БТЕ/мин",
        "Back" => "Назад",
        "Backspace" => "Удалить последнюю цифру",
        "Bars" => "Бары",
        "Bit shift" => "Сдвиг битов",
        "Bits" => "Биты",
        "Bitwise" => "Побитовые",
        "British thermal units" => "британских тепловых единиц",
        "Bytes" => "Байт",
        "Cannot divide by zero" => "Деление на ноль невозможно",
        "Carats" => "карат",
        "Ceiling" => "Округление вверх",
        "Celsius" => "шкала Цельсия",
        "Centigrams" => "сантиграмм",
        "Centimeters" => "Сантиметры",
        "Centimeters per second" => "Сантиметры в секунду",
        "Change keypad" => "Переключить клавиатуру",
        "Change sign" => "Сменить знак",
        "Clear" => "Очистить",
        "Clear entry" => "Очистить ввод",
        "Clear history" => "Очистить журнал",
        "Clear memory" => "Очистить память",
        "Close" => "Закрыть",
        "Minimize" => "Свернуть",
        "Maximize" => "Развернуть",
        "Restore" => "Восстановить",
        "Resize window" => "Изменить размер окна",
        "Close navigation" => "Закрыть меню навигации",
        "Couldn't update rates" => "Не удалось обновить курсы",
        "Cubic centimeters" => "кубических сантиметров",
        "Cubic feet" => "кубических футов",
        "Cubic inches" => "кубических дюймов",
        "Cubic meters" => "кубических метров",
        "Cubic yards" => "кубических ярдов",
        "Cups (US)" => "стаканов (США)",
        "Currency" => "Валюта",
        "Dark" => "Темная",
        "Data" => "Данные",
        "Date" => "Дата",
        "Date calculation" => "Вычисление даты",
        "Date out of range" => "Дата вне диапазона",
        "Days" => "Дни",
        "Decigrams" => "Дециграммы",
        "Decimal separator" => "Десятичный разделитель",
        "Degrees" => "Градусы",
        "Dekagrams" => "декаграмм",
        "Difference" => "Разница",
        "Difference between dates" => "Разница между датами",
        "Divide" => "Разделить",
        "Electron volts" => "Электрон-вольты",
        "Energy" => "Энергия",
        "Enter an expression" => "Введите выражение",
        "Equals" => "Равно",
        "Exabits" => "Эксабиты",
        "Exabytes" => "эксабайт",
        "Exbibits" => "эксбибит",
        "Exbibytes" => "Эксбибайты",
        "Exit always on top" => "Выйти из режима поверх всех окон",
        "Fahrenheit" => "шкала Фаренгейта",
        "Feet" => "Футы",
        "Feet per second" => "Футы в секунду",
        "Floor" => "Округление вниз",
        "Fluid ounces (UK)" => "Жидкие унции (Соединенное Королевство)",
        "Fluid ounces (US)" => "жидких унций (США)",
        "Food calories" => "пищевых калорий",
        "Foot-pounds" => "фут-фунтов",
        "Foot-pounds/minute" => "Фут-фунты в минуту",
        "Fractional part" => "Дробная часть",
        "From" => "С",
        "Function" => "Функция",
        "Gallons (UK)" => "галлонов (Соединенное Королевство)",
        "Gallons (US)" => "галлонов (США)",
        "Gibibits" => "гибибит",
        "Gibibytes" => "гибибайт",
        "Gigabits" => "гигабит",
        "Gigabytes" => "гигабайт",
        "Gradians" => "Градианы",
        "Grams" => "грамм",
        "Graphing" => "Построение графиков",
        "Inequalities" => "Неравенства",
        "Copy graph" => "Копировать график",
        "Zoom in" => "Увеличить",
        "Zoom out" => "Уменьшить",
        "Grid" => "Сетка",
        "Key points" => "Ключевые точки",
        "Root" => "Корень",
        "Minimum" => "Минимум",
        "Maximum" => "Максимум",
        "y-intercept" => "Пересечение с осью y",
        "Intersection" => "Пересечение",
        "Hectares" => "гектаров",
        "Hectograms" => "гектограмм",
        "Hexadecimal C" => "Шестнадцатеричное C",
        "History" => "Журнал",
        "Horsepower (US)" => "Лошадиная сила (США)",
        "Hours" => "Часы",
        "Inches" => "дюймов",
        "Integer part" => "Целая часть",
        "Invalid expression" => "Неверное выражение",
        "Invalid input" => "Недопустимый ввод",
        "Joules" => "джоулей",
        "Keep on top" => "Поверх всех окон",
        "Kelvin" => "шкала Кельвина",
        "Keypad" => "Кнопки",
        "Kibibits" => "Кибибиты",
        "Kibibytes" => "кибибайт",
        "Kilobits" => "килобит",
        "Kilobytes" => "килобайт",
        "Kilograms" => "килограмм",
        "Kilojoules" => "Килоджоули",
        "Kilometers" => "Километры",
        "Kilometers per hour" => "километров в час",
        "Kilopascals" => "Килопаскали",
        "Kilowatt-hours" => "Киловатт-часы",
        "Kilowatts" => "киловатт",
        "Knots" => "узлов",
        "Language" => "Язык",
        "Length" => "Длина",
        "Light" => "Светлая",
        "Liters" => "литров",
        "Logical shift" => "Логический сдвиг",
        "Long tons (UK)" => "длинных тонн (Соединенное Королевство)",
        "Mach" => "число Маха",
        "Mebibits" => "мебибит",
        "Mebibytes" => "мебибайт",
        "Megabits" => "мегабит",
        "Megabytes" => "Мегабайты",
        "Memory" => "Память",
        "Memory: recall, right-click to clear" => "Память: вызвать, правый щелчок очищает",
        "Meters" => "Метры",
        "Meters per second" => "метров в секунду",
        "Metric tonnes" => "Метрические тонны",
        "Microns" => "микрон",
        "Microseconds" => "микросекунд",
        "Microsoft Calculator license" => "Лицензия калькулятора Microsoft",
        "Miles" => "Мили",
        "Miles per hour" => "миль в час",
        "Milligrams" => "миллиграмм",
        "Milliliters" => "миллилитров",
        "Millimeters" => "миллиметров",
        "Millimeters of mercury " => "Миллиметры ртутного столба ",
        "Milliseconds" => "миллисекунд",
        "Minutes" => "минут",
        "Months" => "Месяцы",
        "Multiply" => "Умножить",
        "Nanometers" => "Нанометры",
        "Nautical miles" => "Морские мили",
        "Nibble" => "Полубайт",
        "Open navigation" => "Открыть меню навигации",
        "Open-source reference" => "Исходный код Microsoft",
        "Ounces" => "унций",
        "Overflow" => "Переполнение",
        "Pascals" => "Паскали",
        "Pebibits" => "пебибит",
        "Pebibytes" => "пебибайт",
        "Percent" => "Процент",
        "Petabits" => "Петабиты",
        "Petabytes" => "петабайт",
        "Pints (UK)" => "Пинты (Соединенное Королевство)",
        "Pints (US)" => "Пинты (США)",
        "Pounds" => "фунтов",
        "Pounds per square inch" => "Фунты на квадратный дюйм",
        "Power" => "Мощность",
        "Pressure" => "Давление",
        "Programmer" => "Программист",
        "Pyeong" => "Пхен",
        "Quarts (UK)" => "кварт (Соединенное Королевство)",
        "Quarts (US)" => "кварт (США)",
        "Radians" => "Радианы",
        "Rates as of" => "Курсы на",
        "Recall" => "Вызвать из памяти",
        "Recall memory" => "Вызвать из памяти",
        "Reciprocal" => "Обратное число",
        "Remove expression" => "Удалить выражение",
        "Reset view" => "Сбросить",
        "Result is undefined" => "Результат не определен",
        "Rotate" => "Циклический сдвиг",
        "Same dates" => "Даты совпадают",
        "Scientific" => "Инженерный",
        "Seconds" => "секунд",
        "Settings" => "Параметры",
        "Short tons (US)" => "Короткие тонны (США)",
        "Speed" => "Скорость",
        "Square" => "Квадрат",
        "Square centimeters" => "квадратных сантиметров",
        "Square feet" => "Квадратные футы",
        "Square inches" => "квадратных дюймов",
        "Square kilometers" => "Квадратные километры",
        "Square meters" => "квадратных метров",
        "Square miles" => "Квадратные мили",
        "Square millimeters" => "квадратных миллиметров",
        "Square root" => "Квадратный корень",
        "Square yards" => "квадратных ярдов",
        "Standard" => "Обычный",
        "Stone" => "стоунов",
        "Store" => "Сохранить",
        "Store in memory" => "Сохранить в памяти",
        "Subtract" => "Вычесть",
        "Subtract from memory" => "Вычесть из памяти",
        "Swap units" => "Поменять местами",
        "Tablespoons (UK)" => "столовых ложек (Соединенное Королевство)",
        "Tablespoons (US)" => "столовых ложек (США)",
        "Teaspoons (UK)" => "Чайные ложки (Соединенное Королевство)",
        "Teaspoons (US)" => "чайных ложек (США)",
        "Tebibits" => "тебибит",
        "Tebibytes" => "тебибайт",
        "Temperature" => "Температура",
        "Terabits" => "терабит",
        "Terabytes" => "терабайт",
        "There's no history yet." => "Журнал пока пуст.",
        "There's nothing saved in memory." => "В памяти пока ничего нет.",
        "Thermal calories" => "Калории",
        "Time" => "Время",
        "To" => "По",
        "Today" => "Сегодня",
        "Trace" => "Трассировка",
        "Trigonometry" => "Тригонометрия",
        "Update" => "Обновить",
        "Update rates" => "Обновить курсы",
        "Updating rates…" => "Обновление курсов…",
        "Use system setting" => "Как в Windows",
        "Volume" => "Объем",
        "Watts" => "ватт",
        "Weeks" => "Недели",
        "Weight and mass" => "Вес и масса",
        "Word size" => "Размер слова",
        "Yards" => "ярдов",
        "Years" => "Годы",
        "Yobibits" => "йобибит",
        "Yobibytes" => "йобибайт",
        "Yottabits" => "Йоттабит",
        "Yottabytes" => "Йоттабайт",
        "Zebibits" => "зебибит",
        "Zebibytes" => "зебибайт",
        "Zetabits" => "Зетабиты",
        "Zetabytes" => "Зетабайты",
        "About equal to" => "Примерно равно",
        "Updated" => "Обновлено",
        "United States - Dollar" => "США - Доллар",
        "Kazakhstan - Tenge" => "Казахстан - Тенге",
        "Euro Area - Euro" => "Еврозона - Евро",
        "Russia - Ruble" => "Россия - Рубль",
        "Select which app theme to display" => "Выберите тему приложения",
        "Could not save the theme" => "Не удалось сохранить тему",
        "UI assets © Microsoft Corporation." => "Ресурсы интерфейса © Microsoft.",
        "Send feedback" => "Отправить отзыв",
        "To learn how you can contribute to RustCalc, check out the project on " => {
            "Узнайте, как принять участие в разработке RustCalc, на "
        }
        "Bit" => "Бит",
        _ => text,
    }
}

/// A count of years, months, weeks or days, such as "2 days" or "2 дня".
pub fn duration(count: u32, unit: &str) -> String {
    if !russian() {
        return format!("{count} {unit}{}", if count == 1 { "" } else { "s" });
    }
    let forms = match unit {
        "year" => ["год", "года", "лет"],
        "month" => ["месяц", "месяца", "месяцев"],
        "week" => ["неделя", "недели", "недель"],
        _ => ["день", "дня", "дней"],
    };
    let index = match (count % 100, count % 10) {
        (11..=14, _) => 2,
        (_, 1) => 0,
        (_, 2..=4) => 1,
        _ => 2,
    };
    format!("{count} {}", forms[index])
}

/// A date as the calendar button shows it.
pub fn short_date(date: Date) -> String {
    if russian() {
        date.strftime("%d.%m.%Y").to_string()
    } else {
        date.strftime("%B %-d, %Y").to_string()
    }
}

/// A date with its weekday, as a calculated date shows.
pub fn long_date(date: Date) -> String {
    if russian() {
        short_date(date)
    } else {
        date.strftime("%A, %B %-d, %Y").to_string()
    }
}

/// A local file time, as the currency rates' date shows.
pub fn date_time(time: &jiff::ZonedDateTime) -> String {
    time.strftime(if russian() {
        "%d.%m.%Y %H:%M"
    } else {
        "%-m/%-d/%Y %-I:%M %p"
    })
    .to_string()
}

/// The name of a month, counted from 0 for January.
pub fn month_name(month0: u32) -> String {
    const RUSSIAN: [&str; 12] = [
        "Январь",
        "Февраль",
        "Март",
        "Апрель",
        "Май",
        "Июнь",
        "Июль",
        "Август",
        "Сентябрь",
        "Октябрь",
        "Ноябрь",
        "Декабрь",
    ];
    if russian() {
        RUSSIAN[month0 as usize % 12].to_owned()
    } else {
        Date::new(2001, (month0 % 12 + 1) as i8, 1)
            .map(|date| date.strftime("%B").to_string())
            .unwrap_or_default()
    }
}

/// The calendar's weekday headings, and how many cells precede a month
/// that starts on `first`. Russian weeks start on Monday.
pub fn weekdays(first: Weekday) -> ([&'static str; 7], u32) {
    if russian() {
        (
            ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"],
            first.to_monday_zero_offset() as u32,
        )
    } else {
        (
            ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"],
            first.to_sunday_zero_offset() as u32,
        )
    }
}

pub fn math_input(text: &str) -> String {
    let text = if russian() {
        text.replace(',', ".")
    } else {
        text.to_owned()
    };
    text.replace(';', ",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_dates_in_each_language() {
        let date = Date::new(2024, 2, 9).unwrap();
        let time = jiff::Timestamp::from_second(1_707_486_300)
            .unwrap()
            .to_zoned_datetime(jiff::tz::TimeZone::UTC);
        Language::English.activate();
        assert_eq!(short_date(date), "February 9, 2024");
        assert_eq!(long_date(date), "Friday, February 9, 2024");
        assert_eq!(date_time(&time), "2/9/2024 1:45 PM");
        assert_eq!(month_name(11), "December");
        assert_eq!(weekdays(date.first_of_month().weekday()).1, 4);
        Language::Russian.activate();
        assert_eq!(long_date(date), "09.02.2024");
        assert_eq!(date_time(&time), "09.02.2024 13:45");
        assert_eq!(weekdays(date.first_of_month().weekday()).1, 3);
    }
    #[test]
    fn language_switch_preserves_calculation_and_localizes_units() {
        Language::Russian.activate();
        assert_eq!(tr("Scientific"), "Инженерный");
        assert_eq!(tr("Meters"), "Метры");
        assert_eq!(crate::group_number("12345.67"), "12\u{a0}345,67");
        assert_eq!(math_input("root(3,5;2)"), "root(3.5,2)");
        Language::English.activate();
        assert_eq!(tr("Scientific"), "Scientific");
        assert_eq!(crate::group_number("12345.67"), "12,345.67");
        Language::System.activate();
        assert_eq!(russian(), windows_russian());
    }
}
