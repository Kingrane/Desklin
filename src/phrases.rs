use rand::Rng;
use std::fs;
use std::path::PathBuf;

const DEFAULT_PHRASES: &[&str] = &[
    "Фробулирую пиксели...",
    "Компилирую смысл жизни...",
    "Симулирую бурную деятельность.",
    "Ем 10 МБ ОЗУ, а пафоса на все 16 ГБ.",
    "Консультируюсь с воображаемым сеньором...",
    "Перекладываю байты из пустого в порожнее.",
    "Синхронизирую усы с фазами луны.",
    "У меня в голове рекурсия без выхода.",
    "Твой код хорош, но я бы переписал на Rust.",
    "Тыкнул меня — и что, легче стало?",
    "Ищу утечку памяти... ой, это я сам.",
    "Раскладываю таро на дедлайны.",
    "Немного подпрыгнул, чтобы создать иллюзию прогресса.",
    "Обдумываю план побега на второй монитор.",
    "Мои два нейрона сейчас сильно заняты.",
    "Пью виртуальный кефир, не мешай.",
    "Загружаю мотивацию... 404 Not Found.",
    "Пинаю сборщик мусора. Он не отвечает.",
    "Кажется, я случайно удалил System32. Шучу.",
    "Дефрагментирую мысли... готово на 3%.",
    "Проверяю, не стал ли ты сеньором за последние 5 минут.",
    "Я не баг, я фича на рабочем столе.",
    "Подожди, щас прогрею кэш.",
    "Считаю до бесконечности. Уже на четвёрке.",
    "Оптимизирую ничегонеделание.",
];

const OLD_DEFAULT_PHRASES: &[&str] = &[
    "Мяу. Я тут главный.",
    "Ты уже поел?",
    "Ещё пять минут сна...",
    "Погладь меня, не стесняйся.",
    "Работа подождёт. Я — нет.",
    "У тебя красивый курсор.",
    "Я не сплю, я медитирую.",
    "Кофе — это тоже вода.",
    "Сделаем перерыв?",
    "Я слежу за твоей осанкой.",
    "Ещё один клик — и я мурчу.",
    "Планы на вечер: лежать.",
    "Ты молодец. Серьёзно.",
    "Где моя рыбка?",
    "Не забудь размяться.",
];

pub struct Phrases {
    path: PathBuf,
    lines: Vec<String>,
    last: Option<usize>,
}

impl Phrases {
    pub fn load(path: PathBuf) -> Self {
        let mut lines = fs::read_to_string(&path)
            .map(|text| parse_lines(&text))
            .unwrap_or_default();

        let replace = lines.is_empty() || same_lines(&lines, OLD_DEFAULT_PHRASES);
        if replace {
            lines = defaults();
            let text = lines.join("\r\n") + "\r\n";
            let _ = fs::write(&path, text);
        }

        Self {
            path,
            lines,
            last: None,
        }
    }

    pub fn pick(&mut self) -> String {
        let n = self.lines.len();
        if n == 0 {
            return String::new();
        }
        if n == 1 {
            self.last = Some(0);
            return self.lines[0].clone();
        }
        let mut rng = rand::thread_rng();
        let mut i = rng.gen_range(0..n);
        while Some(i) == self.last {
            i = rng.gen_range(0..n);
        }
        self.last = Some(i);
        self.lines[i].clone()
    }

    pub fn text(&self) -> String {
        self.lines.join("\r\n")
    }

    pub fn set_text(&mut self, text: &str) {
        let lines = parse_lines(text);
        if lines.is_empty() {
            self.lines = defaults();
        } else {
            self.lines = lines;
        }
        self.last = None;
    }

    pub fn reset(&mut self) {
        self.lines = defaults();
        self.last = None;
    }

    pub fn save(&self) -> std::io::Result<()> {
        fs::write(&self.path, self.text() + "\r\n")
    }
}

fn defaults() -> Vec<String> {
    DEFAULT_PHRASES.iter().map(|s| s.to_string()).collect()
}

fn same_lines(lines: &[String], expected: &[&str]) -> bool {
    lines.len() == expected.len()
        && lines
            .iter()
            .zip(expected.iter())
            .all(|(line, expected)| line == expected)
}

fn parse_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}
