use std::{cell::Cell, path::PathBuf};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    #[default]
    System,
    English,
    Russian,
}

#[cfg(windows)]
fn windows_russian() -> bool {
    #[link(name = "kernel32")]
    extern "system" {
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
    pub(crate) fn path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join("RustExpressionCalculator")
                .join("language.txt"),
        )
    }

    pub fn load() -> Self {
        match Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .as_deref()
        {
            Some("ru") => Self::Russian,
            Some("en") => Self::English,
            _ => Self::System,
        }
    }

    pub fn save(self) -> std::io::Result<()> {
        let path =
            Self::path().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            path,
            match self {
                Self::English => "en",
                Self::Russian => "ru",
                Self::System => "system",
            },
        )
    }

    pub fn activate(self) {
        RUSSIAN.set(match self {
            Self::System => windows_russian(),
            Self::Russian => true,
            Self::English => false,
        });
    }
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
        "Calculator" => "Калькулятор",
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
        _ => text,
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
