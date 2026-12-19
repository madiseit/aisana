use std::path::PathBuf;

/// T70.0a: the variables of the old name still work. Each `DECKA_x` without an `AISANA_x` beside it is copied to the
/// new name; returns the old names taken, for the log. Call first thing in `main`, before any thread is started.
pub fn adopt_old_env() -> Vec<String> {
    let mut taken = Vec::new();
    for (name, value) in std::env::vars_os() {
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix("DECKA_")) else { continue };
        let new = format!("AISANA_{rest}");
        if std::env::var_os(&new).is_none() {
            std::env::set_var(&new, value);
            taken.push(rest.to_string());
        }
    }
    taken
}

/// One line per old variable; call after the log is set up.
pub fn log_old_env(taken: &[String]) {
    for rest in taken {
        tracing::warn!("DECKA_{rest} is deprecated, use AISANA_{rest}");
    }
}

/// Config directory: explicit override, then env AISANA_CONFIG_DIR, then `<platform config dir>/Aisana`
/// (the folder of the old name while the settings are still there, `migrate`).
pub fn config_dir(override_dir: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir;
    }
    if let Some(dir) = std::env::var_os("AISANA_CONFIG_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    crate::migrate::config_dir_in(&dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")))
}

#[cfg(test)]
mod old_env_tests {
    #[test]
    fn a_variable_of_the_old_name_is_taken_unless_the_new_one_is_set() {
        std::env::set_var("DECKA_ADOPT_ONE", "old");
        std::env::set_var("DECKA_ADOPT_TWO", "old");
        std::env::set_var("AISANA_ADOPT_TWO", "new");
        let taken = super::adopt_old_env();
        assert_eq!(std::env::var("AISANA_ADOPT_ONE").as_deref(), Ok("old"));
        assert_eq!(std::env::var("AISANA_ADOPT_TWO").as_deref(), Ok("new"));
        assert!(taken.contains(&"ADOPT_ONE".to_string()) && !taken.contains(&"ADOPT_TWO".to_string()));
    }
}
