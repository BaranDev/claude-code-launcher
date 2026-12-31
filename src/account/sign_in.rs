use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use jiff::Zoned;
use serde_json::Value;

use super::claude_cli::ask_claude_in;
use super::limits::UsageLimits;
use super::{AccountNews, check_account, forget_check_time, is_logged_out, read_known_limits};
use crate::profiles::find_config_env;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignIn {
    pub is_signed_in: bool,
    pub email: String,
    organization: String,
}

pub fn parse_sign_in(status: &[u8]) -> Option<SignIn> {
    let answer: Value = serde_json::from_slice(status).ok()?;
    let read = |name: &str| answer[name].as_str().unwrap_or_default().to_string();
    Some(SignIn {
        is_signed_in: !is_logged_out(status),
        email: read("email"),
        organization: read("orgId"),
    })
}

impl SignIn {
    pub fn is_same_login(&self, other: &SignIn) -> bool {
        !self.email.is_empty()
            && self.email == other.email
            && self.organization == other.organization
    }
}

fn ask_account(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let search_path = std::env::var_os("PATH").unwrap_or_default();
    let output = ask_claude_in(find_config_env(dir), &search_path, args)?;
    Some(output.stdout)
}

pub fn read_sign_in(dir: &Path) -> Option<SignIn> {
    parse_sign_in(&ask_account(dir, &["auth", "status"])?)
}

pub fn read_sign_ins(dirs: &[PathBuf]) -> Vec<Option<SignIn>> {
    thread::scope(|scope| {
        let readers: Vec<_> = dirs
            .iter()
            .map(|dir| scope.spawn(|| read_sign_in(dir)))
            .collect();
        readers
            .into_iter()
            .map(|reader| reader.join().ok().flatten())
            .collect()
    })
}

pub fn read_usable_limits(dir: &Path, is_forced: bool) -> Option<UsageLimits> {
    let launcher_dir = dir.join("launcher");
    if is_forced {
        forget_check_time(&launcher_dir);
    }
    let ask = |args: &[&str]| ask_account(dir, args);
    match check_account(&launcher_dir, true, &Zoned::now(), &ask) {
        Some(AccountNews::LoggedOut | AccountNews::Outdated(_)) => None,
        _ => Some(read_known_limits(&launcher_dir)),
    }
}

pub fn skip_first_questions(dir: &Path) {
    let file = dir.join(".claude.json");
    let Some(mut config) = fs::read(&file)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
    else {
        return;
    };
    let Some(fields) = config.as_object_mut() else {
        return;
    };
    if fields.contains_key("hasCompletedOnboarding") {
        return;
    }
    fields.insert("hasCompletedOnboarding".to_string(), Value::Bool(true));
    if let Ok(text) = serde_json::to_string_pretty(&config) {
        let _ = fs::write(file, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_is_known_by_its_mail_and_its_organization() {
        let read = |status: &str| parse_sign_in(status.as_bytes()).unwrap();
        let main = read(r#"{"loggedIn":true,"email":"a@x.com","orgId":"1"}"#);
        assert!(main.is_signed_in);
        assert_eq!(main.email, "a@x.com");
        assert!(main.is_same_login(&main.clone()));
        let team = read(r#"{"loggedIn":true,"email":"a@x.com","orgId":"2"}"#);
        assert!(!main.is_same_login(&team));
        let none = read(r#"{"loggedIn":false,"apiProvider":"firstParty"}"#);
        assert!(!none.is_signed_in);
        assert!(!none.is_same_login(&none.clone()));
        assert_eq!(parse_sign_in(b"error"), None);
    }

    #[test]
    fn the_first_questions_are_skipped_and_the_rest_of_the_file_stays() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(".claude.json");
        skip_first_questions(dir.path());
        assert!(!file.exists());
        fs::write(&file, r#"{"machineID":"m"}"#).unwrap();
        skip_first_questions(dir.path());
        let read = || serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(read()["machineID"], "m");
        assert_eq!(read()["hasCompletedOnboarding"], true);
        fs::write(&file, r#"{"hasCompletedOnboarding":false}"#).unwrap();
        skip_first_questions(dir.path());
        assert_eq!(read()["hasCompletedOnboarding"], false);
        fs::write(&file, "broken").unwrap();
        skip_first_questions(dir.path());
        assert_eq!(fs::read_to_string(&file).unwrap(), "broken");
    }
}
