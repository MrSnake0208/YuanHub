use chrono::{Days, Local, NaiveDate};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::PathBuf,
    sync::Mutex,
};
use tracing_subscriber::fmt::writer::MakeWriterExt;
use yuanhub_server::config::Properties;

struct Rolling {
    file: File,
    path: PathBuf,
    day: NaiveDate,
    size: u64,
    limit: u64,
    history: u64,
}

impl Rolling {
    fn open(path: PathBuf, limit: u64, history: u64, clean: bool) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let meta = file.metadata()?;
        let day = chrono::DateTime::<Local>::from(meta.modified()?).date_naive();
        let writer = Self { file, path, day, size: meta.len(), limit, history };
        if clean { writer.clean(Local::now().date_naive())?; }
        Ok(writer)
    }

    fn clean(&self, today: NaiveDate) -> io::Result<()> {
        if self.history == 0 { return Ok(()); }
        let Some(cutoff) = today.checked_sub_days(Days::new(self.history)) else { return Ok(()) };
        let Some(name) = self.path.file_name().and_then(|s| s.to_str()) else { return Ok(()) };
        let prefix = format!("{name}.");
        for entry in fs::read_dir(self.path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(".".as_ref()))? {
            let entry = entry?;
            let name = entry.file_name();
            if let Some((date, index)) = name.to_str().and_then(|s| s.strip_prefix(&prefix))
                .and_then(|s| s.split_once('.'))
                && index.parse::<u32>().is_ok()
                && date.len() == 10
                && NaiveDate::parse_from_str(date,"%Y-%m-%d").is_ok_and(|d| d < cutoff)
                && entry.file_type()?.is_file()
            {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    }

    fn rotate(&mut self, today: NaiveDate) -> io::Result<()> {
        let mut index = 0u32;
        loop {
            let mut target = self.path.as_os_str().to_owned();
            target.push(format!(".{}.{index}", self.day));
            if !PathBuf::from(&target).try_exists()? {
                fs::rename(&self.path, target)?;
                break;
            }
            index = index.checked_add(1).ok_or_else(|| io::Error::other("too many logs"))?;
        }
        self.file = OpenOptions::new().create(true).append(true).open(&self.path)?;
        let new_day = self.day != today;
        self.day = today;
        self.size = 0;
        if new_day { self.clean(today)?; }
        Ok(())
    }
}

impl Write for Rolling {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let today = Local::now().date_naive();
        if self.size > 0 && (self.day != today || self.size >= self.limit) {
            self.rotate(today)?;
        }
        self.day = today;
        let count = self.file.write(bytes)?;
        self.size += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

pub fn init(config: &Properties) -> Result<(), &'static str> {
    // Never enable verbose driver logging: it can contain commands or connection details.
    let level = match std::env::var("YUANHUB_LOG_LEVEL").as_deref() {
        Ok("warn") => tracing::Level::WARN,
        Ok("error") => tracing::Level::ERROR,
        _ => tracing::Level::INFO,
    };
    let subscriber = tracing_subscriber::fmt().json().with_target(false).with_max_level(level);
    let path = config.get("logging.file.name");
    if path.trim().is_empty() {
        subscriber.init();
    } else {
        let limit = config.size("logging.logback.rollingpolicy.max-file-size")?;
        if limit == 0 { return Err("invalid log size"); }
        let writer = Rolling::open(path.into(), limit as u64,
            config.parse("logging.logback.rollingpolicy.max-history")?,
            config.parse("logging.logback.rollingpolicy.clean-history-on-start")?)
            .map_err(|_| "cannot initialize log file")?;
        subscriber.with_writer(io::stdout.and(Mutex::new(writer))).init();
    }
    Ok(())
}
