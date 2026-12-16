use chrono::{Local, Timelike};
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    event::{poll, read, Event, KeyCode},
    execute, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{
        self, BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate,
        EnterAlternateScreen, LeaveAlternateScreen,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::CString,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

const DIGITS: [(&str, [&str; 7]); 11] = [
    (
        "0",
        [
            "█████",
            "██ ██",
            "██ ██",
            "██ ██",
            "██ ██",
            "██ ██",
            "█████",
        ],
    ),
    (
        "1",
        [
            "  ██ ",
            " ███ ",
            "  ██ ",
            "  ██ ",
            "  ██ ",
            "  ██ ",
            "█████",
        ],
    ),
    (
        "2",
        [
            "█████",
            "   ██",
            "   ██",
            "█████",
            "██   ",
            "██   ",
            "█████",
        ],
    ),
    (
        "3",
        [
            "█████",
            "   ██",
            "   ██",
            "█████",
            "   ██",
            "   ██",
            "█████",
        ],
    ),
    (
        "4",
        [
            "██ ██",
            "██ ██",
            "██ ██",
            "█████",
            "   ██",
            "   ██",
            "   ██",
        ],
    ),
    (
        "5",
        [
            "█████",
            "██   ",
            "██   ",
            "█████",
            "   ██",
            "   ██",
            "█████",
        ],
    ),
    (
        "6",
        [
            "████ ",
            "██   ",
            "██   ",
            "█████",
            "██ ██",
            "██ ██",
            "█████",
        ],
    ),
    (
        "7",
        [
            "█████",
            "   ██",
            "   ██",
            "  ███",
            "  ██ ",
            "  ██ ",
            "  ██ ",
        ],
    ),
    (
        "8",
        [
            "█████",
            "██ ██",
            "██ ██",
            "█████",
            "██ ██",
            "██ ██",
            "█████",
        ],
    ),
    (
        "9",
        [
            "█████",
            "██ ██",
            "██ ██",
            "█████",
            "   ██",
            "   ██",
            "█████",
        ],
    ),
    (":", [" ", "█", "█", " ", "█", "█", " "]),
];

const COMPACT_DIGITS: [(&str, [&str; 5]); 11] = [
    ("0", ["███", "█ █", "█ █", "█ █", "███"]),
    ("1", [" ██", "  █", "  █", "  █", "███"]),
    ("2", ["███", "  █", "███", "█  ", "███"]),
    ("3", ["███", "  █", "███", "  █", "███"]),
    ("4", ["█ █", "█ █", "███", "  █", "  █"]),
    ("5", ["███", "█  ", "███", "  █", "███"]),
    ("6", ["███", "█  ", "███", "█ █", "███"]),
    ("7", ["███", "  █", "  █", " █ ", " █ "]),
    ("8", ["███", "█ █", "███", "█ █", "███"]),
    ("9", ["███", "█ █", "███", "  █", "███"]),
    (":", [" ", "█", " ", "█", " "]),
];

#[derive(Clone, Copy)]
struct Theme {
    name: &'static str,
    description: &'static str,
    digits: u8,
    accent: u8,
    muted: u8,
    background: u8,
}

const THEMES: [Theme; 5] = [
    Theme {
        name: "midnight",
        description: "cool cyan on deep blue",
        digits: 51,
        accent: 45,
        muted: 110,
        background: 17,
    },
    Theme {
        name: "ember",
        description: "warm orange on dark red",
        digits: 214,
        accent: 208,
        muted: 137,
        background: 52,
    },
    Theme {
        name: "forest",
        description: "fresh green on deep green",
        digits: 120,
        accent: 78,
        muted: 107,
        background: 22,
    },
    Theme {
        name: "violet",
        description: "soft purple on indigo",
        digits: 183,
        accent: 141,
        muted: 103,
        background: 53,
    },
    Theme {
        name: "mono",
        description: "clean grayscale",
        digits: 255,
        accent: 250,
        muted: 245,
        background: 0,
    },
];

#[derive(Debug, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    theme: String,
    seconds: bool,
    hour_format: u8,
    clock_size: u8,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: "midnight".into(),
            seconds: true,
            hour_format: 24,
            clock_size: 50,
        }
    }
}

struct Options {
    config_path: PathBuf,
    theme: Option<String>,
    seconds: Option<bool>,
    hour_format: Option<u8>,
}

fn theme_by_name(name: &str) -> Option<Theme> {
    THEMES.iter().copied().find(|theme| theme.name == name)
}

fn validate_config(config: Config) -> Result<Config, String> {
    if theme_by_name(&config.theme).is_none() {
        return Err(format!("unknown theme in settings: {}", config.theme));
    }
    if !matches!(config.hour_format, 12 | 24) {
        return Err("hour_format in settings must be 12 or 24".into());
    }
    if !(20..=100).contains(&config.clock_size) || config.clock_size % 10 != 0 {
        return Err("clock_size in settings must be between 20 and 100 in steps of 10".into());
    }
    Ok(config)
}

fn config_path() -> Result<PathBuf, String> {
    if let Some(directory) = env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(directory).join("clock-cli/config.json"));
    }
    let home = env::var_os("HOME").ok_or("could not determine home directory")?;
    Ok(PathBuf::from(home).join(".config/clock-cli/config.json"))
}

fn load_config(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        return Ok(Config::default());
    }
    let contents = fs::read_to_string(path)
        .map_err(|error| format!("could not read settings at {}: {error}", path.display()))?;
    let config: Config = serde_json::from_str(&contents)
        .map_err(|error| format!("invalid settings at {}: {error}", path.display()))?;
    validate_config(config)
}

fn save_config(path: &Path, config: &Config) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let contents = serde_json::to_string_pretty(config).map_err(io::Error::other)?;
    fs::write(path, format!("{contents}\n"))
}

fn format_time(
    hour: u32,
    minute: u32,
    second: u32,
    seconds: bool,
    hour_format: u8,
) -> (String, Option<&'static str>) {
    let (hour, meridiem) = if hour_format == 12 {
        let meridiem = if hour < 12 { "AM" } else { "PM" };
        (
            match hour % 12 {
                0 => 12,
                value => value,
            },
            Some(meridiem),
        )
    } else {
        (hour, None)
    };
    let value = if seconds {
        format!("{hour:02}:{minute:02}:{second:02}")
    } else {
        format!("{hour:02}:{minute:02}")
    };
    (value, meridiem)
}

fn initialize_locale() -> Result<Option<String>, String> {
    static LOCALE: OnceLock<Result<Option<String>, String>> = OnceLock::new();
    LOCALE
        .get_or_init(|| {
            let environment_locale = CString::new("").expect("empty locale has no NUL bytes");
            // Locale setup happens once, before the clock starts rendering.
            if !unsafe { libc::setlocale(libc::LC_ALL, environment_locale.as_ptr()) }.is_null() {
                return Ok(None);
            }

            for fallback in [b"C.UTF-8\0".as_slice(), b"C\0".as_slice()] {
                let fallback = CString::new(&fallback[..fallback.len() - 1])
                    .expect("static locale has no interior NUL bytes");
                if !unsafe { libc::setlocale(libc::LC_ALL, fallback.as_ptr()) }.is_null() {
                    return Ok(Some(
                        "system locale is unavailable; using the English C locale".into(),
                    ));
                }
            }
            Err("could not initialize a system or fallback locale".into())
        })
        .clone()
}

fn strftime_localized(now: &chrono::DateTime<Local>, format: &str) -> Result<String, String> {
    let format = CString::new(format).expect("date format has no NUL bytes");
    let timestamp = now.timestamp() as libc::time_t;
    let mut broken_down = unsafe { std::mem::zeroed::<libc::tm>() };
    if unsafe { libc::localtime_r(&timestamp, &mut broken_down) }.is_null() {
        return Err("could not convert the current time for locale formatting".into());
    }

    let mut buffer = [0_u8; 256];
    let length = unsafe {
        libc::strftime(
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            format.as_ptr(),
            &broken_down,
        )
    };
    if length == 0 {
        return Err("locale produced an empty date string".into());
    }
    Ok(String::from_utf8_lossy(&buffer[..length]).into_owned())
}

fn uppercase_first(text: String) -> String {
    let Some(first) = text.chars().next() else {
        return text;
    };
    first
        .to_uppercase()
        .chain(text[first.len_utf8()..].chars())
        .collect()
}

fn format_date(now: &chrono::DateTime<Local>) -> Result<[String; 2], String> {
    initialize_locale()?;
    Ok([
        uppercase_first(strftime_localized(now, "%A")?),
        strftime_localized(now, "%d %B %Y")?,
    ])
}

fn glyph(character: char) -> Option<&'static [&'static str; 7]> {
    DIGITS
        .iter()
        .find(|(key, _)| key.starts_with(character))
        .map(|(_, rows)| rows)
}

fn render_digits(value: &str, scale: usize) -> Vec<String> {
    let mut rows = vec![String::new(); 7];
    let characters: Vec<char> = value.chars().collect();
    for (index, character) in characters.iter().enumerate() {
        let pattern = glyph(*character).expect("time contains only digits and colons");
        for (row_index, pixels) in pattern.iter().enumerate() {
            for pixel in pixels.chars() {
                let cell = if pixel == ' ' { ' ' } else { '█' };
                rows[row_index].extend(std::iter::repeat(cell).take(scale));
            }
            if index + 1 < characters.len() {
                rows[row_index].extend(std::iter::repeat(' ').take(scale));
            }
        }
    }
    rows.into_iter()
        .flat_map(|row| std::iter::repeat(row).take(scale))
        .collect()
}

fn render_compact_digits(value: &str) -> Vec<String> {
    let mut rows = vec![String::new(); 5];
    let characters: Vec<char> = value.chars().collect();
    for (index, character) in characters.iter().enumerate() {
        let pattern = COMPACT_DIGITS
            .iter()
            .find(|(key, _)| key.starts_with(*character))
            .map(|(_, rows)| rows)
            .expect("time contains only digits and colons");
        for (row_index, pixels) in pattern.iter().enumerate() {
            rows[row_index].push_str(pixels);
            if index + 1 < characters.len() {
                rows[row_index].push(' ');
            }
        }
    }
    rows
}

fn clock_art(value: &str, columns: u16, lines: u16, size_percent: u8) -> Vec<String> {
    let base_width = value
        .chars()
        .map(|character| glyph(character).unwrap()[0].chars().count())
        .sum::<usize>()
        + value.chars().count().saturating_sub(1);
    let width_scale = usize::from(columns.saturating_sub(2)) / base_width.max(1);
    let height_scale = usize::from(lines) / 7;
    let max_scale = width_scale.min(height_scale).max(1);
    if max_scale * usize::from(size_percent) < 100 {
        return render_compact_digits(value);
    }
    let scale = (max_scale * usize::from(size_percent) + 50) / 100;
    let scale = scale.max(1);
    render_digits(value, scale)
}

#[derive(Clone, Copy)]
enum Alignment {
    Left,
    Center,
}

fn align_text(text: &str, width: u16, alignment: Alignment) -> String {
    let text_width = text.chars().count();
    let available_width = usize::from(width).max(text_width);
    let padding = available_width.saturating_sub(text_width);
    let left_padding = match alignment {
        Alignment::Left => 0,
        Alignment::Center => padding / 2,
    };
    let right_padding = available_width - text_width - left_padding;
    format!(
        "{}{}{}",
        " ".repeat(left_padding),
        text,
        " ".repeat(right_padding)
    )
}

fn write_line<W: Write>(
    stdout: &mut W,
    row: u16,
    text: &str,
    width: u16,
    foreground: u8,
    background: u8,
    alignment: Alignment,
) -> io::Result<()> {
    queue!(
        stdout,
        MoveTo(0, row),
        SetForegroundColor(Color::AnsiValue(foreground)),
        SetBackgroundColor(Color::AnsiValue(background)),
        Print(align_text(text, width, alignment)),
        ResetColor
    )
}

fn put_row(
    rows: &mut [(String, u8, u8, Alignment)],
    row: u16,
    text: String,
    foreground: u8,
    background: u8,
    alignment: Alignment,
) {
    if let Some(target) = rows.get_mut(usize::from(row)) {
        *target = (text, foreground, background, alignment);
    }
}

fn draw<W: Write>(
    stdout: &mut W,
    theme: Theme,
    config: &Config,
    width: u16,
    height: u16,
    clear_screen: bool,
    menu_open: bool,
    selected_option: usize,
) -> io::Result<()> {
    let now = Local::now();
    let mut frame = Vec::new();
    queue!(
        frame,
        BeginSynchronizedUpdate,
        SetBackgroundColor(Color::AnsiValue(theme.background))
    )?;
    if clear_screen {
        queue!(frame, MoveTo(0, 0), Clear(ClearType::All))?;
    }
    let mut rows = vec![
        (
            String::new(),
            theme.muted,
            theme.background,
            Alignment::Center
        );
        usize::from(height)
    ];

    for (row, line) in format_date(&now)
        .map_err(|error| io::Error::new(io::ErrorKind::Other, error))?
        .into_iter()
        .enumerate()
    {
        put_row(
            &mut rows,
            row as u16,
            line,
            theme.accent,
            theme.background,
            Alignment::Left,
        );
    }

    if menu_open {
        let body_top = 2;
        let body_height = height.saturating_sub(3);
        let first_row = body_top + body_height.saturating_sub(6) / 2;
        put_row(
            &mut rows,
            first_row,
            "IMPOSTAZIONI".into(),
            theme.digits,
            theme.background,
            Alignment::Center,
        );
        let options = [
            format!("Tema: {}", config.theme),
            format!("Secondi: {}", if config.seconds { "sì" } else { "no" }),
            format!("Dimensione orologio: {}%", config.clock_size),
            format!("Formato: {} ore", config.hour_format),
        ];
        for (index, option) in options.into_iter().enumerate() {
            let is_selected = index == selected_option;
            put_row(
                &mut rows,
                first_row + 1 + index as u16,
                format!("{} {}", if is_selected { ">" } else { " " }, option),
                if is_selected {
                    theme.background
                } else {
                    theme.accent
                },
                if is_selected {
                    theme.accent
                } else {
                    theme.background
                },
                Alignment::Center,
            );
        }
        put_row(
            &mut rows,
            first_row + 5,
            "↑/↓ scegli   ←/→ modifica   Invio conferma".into(),
            theme.muted,
            theme.background,
            Alignment::Center,
        );
    } else {
        let (time, meridiem) = format_time(
            now.hour(),
            now.minute(),
            now.second(),
            config.seconds,
            config.hour_format,
        );
        let body_top = 2;
        let body_height = height.saturating_sub(3);
        let art = clock_art(&time, width, body_height, config.clock_size);
        let extra_row = u16::from(meridiem.is_some());
        let total_height = art.len() as u16 + extra_row;
        let first_row = body_top + body_height.saturating_sub(total_height) / 2;
        for (index, line) in art.into_iter().enumerate() {
            put_row(
                &mut rows,
                first_row + index as u16,
                line,
                theme.digits,
                theme.background,
                Alignment::Center,
            );
        }
        if let Some(meridiem) = meridiem {
            put_row(
                &mut rows,
                first_row + total_height - 1,
                meridiem.to_string(),
                theme.accent,
                theme.background,
                Alignment::Center,
            );
        }
    }

    let footer = if menu_open {
        "m / Esc chiudi   q esci"
    } else {
        "m menù   q esci"
    };
    if height > 0 {
        put_row(
            &mut rows,
            height - 1,
            footer.into(),
            theme.muted,
            theme.background,
            Alignment::Center,
        );
    }

    for (row, (text, foreground, background, alignment)) in rows.iter().enumerate() {
        write_line(
            &mut frame,
            row as u16,
            text,
            width,
            *foreground,
            *background,
            *alignment,
        )?;
    }
    queue!(frame, EndSynchronizedUpdate)?;
    stdout.write_all(&frame)?;
    stdout.flush()
}

fn update_menu_option(config: &mut Config, selected: usize, key: KeyCode) -> bool {
    let direction = match key {
        KeyCode::Left | KeyCode::Char('-') => -1,
        KeyCode::Right | KeyCode::Enter | KeyCode::Char('+') | KeyCode::Char(' ') => 1,
        _ => return false,
    };
    let old_theme = config.theme.clone();
    let old_seconds = config.seconds;
    let old_size = config.clock_size;
    let old_hour_format = config.hour_format;
    match selected {
        0 => {
            let index = THEMES
                .iter()
                .position(|theme| theme.name == config.theme)
                .unwrap();
            let next =
                (index as isize + direction as isize).rem_euclid(THEMES.len() as isize) as usize;
            config.theme = THEMES[next].name.into();
        }
        1 => config.seconds = !config.seconds,
        2 => {
            config.clock_size =
                (i16::from(config.clock_size) + direction * 10).clamp(20, 100) as u8;
        }
        3 => config.hour_format = if config.hour_format == 24 { 12 } else { 24 },
        _ => return false,
    }
    config.theme != old_theme
        || config.seconds != old_seconds
        || config.clock_size != old_size
        || config.hour_format != old_hour_format
}

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        terminal::enable_raw_mode()?;
        if let Err(error) = execute!(
            io::stdout(),
            EnterAlternateScreen,
            Hide,
            SetBackgroundColor(Color::AnsiValue(THEMES[0].background)),
            Clear(ClearType::All)
        ) {
            let _ = terminal::disable_raw_mode();
            return Err(error);
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), ResetColor, Show, LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
    }
}

fn run(mut config: Config, path: &Path) -> Result<(), String> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err("clock-cli needs an interactive terminal".into());
    }
    let _terminal = TerminalGuard::enter()
        .map_err(|error| format!("could not initialize terminal: {error}"))?;
    let mut stdout = io::stdout();
    let mut last_draw = None;
    let mut last_size = None;
    let mut menu_open = false;
    let mut selected_option = 0;
    loop {
        if last_draw.map_or(true, |last: std::time::Instant| {
            last.elapsed() >= Duration::from_secs(1)
        }) {
            let (width, height) = terminal::size()
                .map_err(|error| format!("could not read terminal size: {error}"))?;
            let size = (width, height);
            draw(
                &mut stdout,
                theme_by_name(&config.theme).unwrap(),
                &config,
                width,
                height,
                last_size != Some(size),
                menu_open,
                selected_option,
            )
            .map_err(|error| format!("could not draw clock: {error}"))?;
            last_draw = Some(std::time::Instant::now());
            last_size = Some(size);
        }
        if poll(Duration::from_millis(50))
            .map_err(|error| format!("could not read keyboard: {error}"))?
        {
            if let Event::Key(event) =
                read().map_err(|error| format!("could not read keyboard: {error}"))?
            {
                match event.code {
                    KeyCode::Char('q') => return Ok(()),
                    KeyCode::Char('m') => {
                        menu_open = !menu_open;
                        last_draw = None;
                    }
                    KeyCode::Esc if menu_open => {
                        menu_open = false;
                        last_draw = None;
                    }
                    KeyCode::Esc => return Ok(()),
                    KeyCode::Up if menu_open => {
                        selected_option = (selected_option + 3) % 4;
                        last_draw = None;
                    }
                    KeyCode::Down if menu_open => {
                        selected_option = (selected_option + 1) % 4;
                        last_draw = None;
                    }
                    key if menu_open => {
                        if update_menu_option(&mut config, selected_option, key) {
                            save_config(path, &config)
                                .map_err(|error| format!("could not save settings: {error}"))?;
                            last_draw = None;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn list_themes() {
    for theme in THEMES {
        println!("{:<10} {}", theme.name, theme.description);
    }
}

fn print_help() {
    println!(
        "clock-cli — a large, minimal clock for your terminal\n\n\
         Usage: clock-cli [OPTIONS]\n\n\
         Options:\n\
           -t, --theme <NAME>  Use a theme for this session\n\
               --list-themes  Show available themes and exit\n\
               --12-hour      Use a 12-hour clock\n\
               --24-hour      Use a 24-hour clock\n\
               --seconds      Show seconds\n\
               --no-seconds   Hide seconds\n\
               --config <PATH> Use a custom settings file\n\
           -h, --help         Print help\n\
           -V, --version      Print version\n\n\
         Keys: q quit, m open/close settings, arrows select and change options"
    );
}

fn parse_args() -> Result<Option<Options>, String> {
    let mut options = Options {
        config_path: config_path()?,
        theme: None,
        seconds: None,
        hour_format: None,
    };
    let mut args = env::args().skip(1);
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("clock-cli {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--list-themes" => {
                list_themes();
                return Ok(None);
            }
            "-t" | "--theme" => {
                let name = args.next().ok_or("--theme requires a name")?;
                if theme_by_name(&name).is_none() {
                    return Err(format!(
                        "unknown theme '{name}'. Use --list-themes to see available themes."
                    ));
                }
                options.theme = Some(name);
            }
            "--12-hour" => options.hour_format = Some(12),
            "--24-hour" => options.hour_format = Some(24),
            "--seconds" => options.seconds = Some(true),
            "--no-seconds" => options.seconds = Some(false),
            "--config" => {
                options.config_path = PathBuf::from(args.next().ok_or("--config requires a path")?);
            }
            _ => {
                return Err(format!(
                    "unknown argument: {argument}\nUse --help for usage."
                ))
            }
        }
    }
    Ok(Some(options))
}

fn main() {
    let result = (|| {
        let Some(options) = parse_args()? else {
            return Ok(());
        };
        let mut config = load_config(&options.config_path)?;
        if let Some(theme) = options.theme {
            config.theme = theme;
        }
        if let Some(seconds) = options.seconds {
            config.seconds = seconds;
        }
        if let Some(hour_format) = options.hour_format {
            config.hour_format = hour_format;
        }
        if let Some(warning) = initialize_locale()? {
            eprintln!("clock-cli: warning: {warning}");
        }
        run(config, &options.config_path)
    })();
    if let Err(error) = result {
        eprintln!("clock-cli: {error}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_both_clock_styles() {
        assert_eq!(format_time(18, 30, 45, true, 24), ("18:30:45".into(), None));
        assert_eq!(format_time(18, 30, 45, false, 24), ("18:30".into(), None));
        assert_eq!(
            format_time(18, 30, 45, false, 12),
            ("06:30".into(), Some("PM"))
        );
        assert_eq!(
            format_time(0, 5, 0, true, 12),
            ("12:05:00".into(), Some("AM"))
        );
    }

    #[test]
    fn renders_scaled_block_digits() {
        let rows = render_digits("12", 2);
        assert_eq!(rows.len(), 14);
        assert_eq!(rows[0].chars().count(), 22);
        assert!(rows.iter().any(|row| row.contains('█')));
    }

    #[test]
    fn formats_date_as_system_text() {
        let date = format_date(&Local::now()).unwrap();
        assert_eq!(date.len(), 2);
        assert!(date[1].contains(' '));
        assert!(date.iter().all(|line| !line.contains('█')));
        assert!(date[0].chars().next().unwrap().is_uppercase());
    }

    #[test]
    fn each_digit_is_one_connected_shape() {
        for (digit, pattern) in DIGITS.iter().take(10) {
            let pixels: Vec<Vec<bool>> = pattern
                .iter()
                .map(|row| row.chars().map(|pixel| pixel != ' ').collect())
                .collect();
            let mut visited = vec![vec![false; 5]; 7];
            let start = (0..7)
                .flat_map(|y| (0..5).map(move |x| (y, x)))
                .find(|&(y, x)| pixels[y][x])
                .unwrap();
            let mut pending = vec![start];
            visited[start.0][start.1] = true;

            while let Some((y, x)) = pending.pop() {
                let neighbors = [
                    y.checked_sub(1).map(|next| (next, x)),
                    (y + 1 < 7).then_some((y + 1, x)),
                    x.checked_sub(1).map(|next| (y, next)),
                    (x + 1 < 5).then_some((y, x + 1)),
                ];
                for (next_y, next_x) in neighbors.into_iter().flatten() {
                    if pixels[next_y][next_x] && !visited[next_y][next_x] {
                        visited[next_y][next_x] = true;
                        pending.push((next_y, next_x));
                    }
                }
            }

            assert!(
                pixels.iter().enumerate().all(|(y, row)| row
                    .iter()
                    .enumerate()
                    .all(|(x, &pixel)| !pixel || visited[y][x])),
                "digit {digit} has disconnected pixels"
            );
        }
    }

    #[test]
    fn chooses_theme_and_validates_settings() {
        assert_eq!(theme_by_name("ember").unwrap().digits, 214);
        assert!(theme_by_name("unknown").is_none());
        assert!(validate_config(Config {
            theme: "missing".into(),
            ..Config::default()
        })
        .is_err());
        assert!(validate_config(Config {
            hour_format: 13,
            ..Config::default()
        })
        .is_err());
        assert!(validate_config(Config {
            clock_size: 45,
            ..Config::default()
        })
        .is_err());
        assert!(validate_config(Config {
            clock_size: 20,
            ..Config::default()
        })
        .is_ok());
    }

    #[test]
    fn scales_clock_to_terminal_dimensions() {
        let compact = clock_art("18:30:45", 80, 22, 20);
        assert_eq!(compact.len(), 5);
        assert_eq!(compact[0].chars().count(), 27);

        let standard = clock_art("18:30:45", 80, 19, 50);
        assert_eq!(standard.len(), 7);
        assert_eq!(standard[0].chars().count(), 39);

        let large = clock_art("18:30:45", 160, 45, 50);
        assert_eq!(large.len(), 14);
        assert_eq!(large[0].chars().count(), 78);

        let full_size = clock_art("18:30:45", 160, 45, 100);
        assert_eq!(full_size.len(), 28);
        assert_eq!(full_size[0].chars().count(), 156);
    }

    #[test]
    fn menu_updates_and_persists_preferences() {
        let mut config = Config::default();
        assert!(update_menu_option(&mut config, 1, KeyCode::Enter));
        assert!(!config.seconds);
        assert!(update_menu_option(&mut config, 2, KeyCode::Right));
        assert_eq!(config.clock_size, 60);
        for _ in 0..4 {
            assert!(update_menu_option(&mut config, 2, KeyCode::Left));
        }
        assert_eq!(config.clock_size, 20);
        assert!(!update_menu_option(&mut config, 2, KeyCode::Left));
        assert!(update_menu_option(&mut config, 3, KeyCode::Enter));
        assert_eq!(config.hour_format, 12);
    }

    #[test]
    fn refresh_frame_is_synchronized_without_clearing_the_screen() {
        let mut frame = Vec::new();
        draw(
            &mut frame,
            THEMES[0],
            &Config::default(),
            80,
            24,
            false,
            true,
            0,
        )
        .unwrap();
        let frame = String::from_utf8(frame).unwrap();

        assert!(frame.contains("\x1b[?2026h"));
        assert!(frame.contains("\x1b[?2026l"));
        assert!(!frame.contains("\x1b[2J"));
        assert!(frame.contains("IMPOSTAZIONI"));
        assert!(frame.contains("Dimensione orologio: 50%"));
        assert!(!frame.contains("menu ["));
    }
}
