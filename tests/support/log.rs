use super::home::Home;

pub fn log_says(home: &Home, text: &str) -> bool {
    std::fs::read_to_string(home.log_path()).is_ok_and(|log| log.contains(text))
}
