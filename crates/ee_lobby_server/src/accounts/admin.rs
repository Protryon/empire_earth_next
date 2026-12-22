//! The server's command line for an admin: `ee-lobby-server admin <command> <name>` ([`run`]). Each command is a
//! function of its own, on the server's state.
//!
//! - `reset-password <name>`: a new password, read from stdin (never from the command line); every session ends.
//! - `delete-account <name>`: deletes the account, as `DELETE /v1/accounts/me` does.
//! - `verify-email <name>`: marks the account's email verified (a server without mail has no other way).

use std::io::BufRead;

use ee_lobby_api::validate::check_password;
use ee_lobby_api::Account;

use crate::error::ApiError;
use crate::state::AppState;

/// Why an admin command failed.
#[derive(Debug)]
pub enum AdminError {
    /// The command line is wrong; the text is the usage.
    Usage(String),
    /// No account has that name.
    NoSuchAccount(String),
    /// The new password is refused (too short, too long, the name).
    Refused(String),
    /// A database or server fault.
    Internal(String),
}

impl std::fmt::Display for AdminError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Usage(usage) => f.write_str(usage),
            Self::NoSuchAccount(name) => write!(f, "no account is named {name:?}"),
            Self::Refused(why) => write!(f, "refused: {why}"),
            Self::Internal(message) => write!(f, "failed: {message}"),
        }
    }
}

impl std::error::Error for AdminError {}

impl From<ApiError> for AdminError {
    fn from(error: ApiError) -> Self {
        match error {
            ApiError::Problem(problem) => Self::Refused(problem.detail.unwrap_or(problem.title)),
            ApiError::Internal(message) => Self::Internal(message),
        }
    }
}

/// The usage text.
pub const USAGE: &str = "usage: ee-lobby-server [serve]\n       \
ee-lobby-server admin reset-password <name>   (the new password on stdin)\n       \
ee-lobby-server admin delete-account <name>\n       \
ee-lobby-server admin verify-email <name>";

/// A parsed admin command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    ResetPassword { name: String },
    DeleteAccount { name: String },
    VerifyEmail { name: String },
}

impl Command {
    /// The command from the arguments after `admin`.
    pub fn parse(args: &[String]) -> Result<Self, AdminError> {
        let [command, name] = args else { return Err(AdminError::Usage(USAGE.to_owned())) };
        let name = name.clone();
        match command.as_str() {
            "reset-password" => Ok(Self::ResetPassword { name }),
            "delete-account" => Ok(Self::DeleteAccount { name }),
            "verify-email" => Ok(Self::VerifyEmail { name }),
            _ => Err(AdminError::Usage(USAGE.to_owned())),
        }
    }
}

/// Runs `command`; `stdin` gives a new password. Returns what to print.
pub async fn run(state: &AppState, command: Command, stdin: impl BufRead) -> Result<String, AdminError> {
    match command {
        Command::ResetPassword { name } => {
            let password = read_password(stdin)?;
            reset_password(state, &name, password).await?;
            Ok(format!("{name}: password set; every session ended"))
        }
        Command::DeleteAccount { name } => {
            delete_account(state, &name).await?;
            Ok(format!("{name}: deleted"))
        }
        Command::VerifyEmail { name } => {
            verify_email(state, &name).await?;
            Ok(format!("{name}: email verified"))
        }
    }
}

/// The first line of `stdin`, without its line end.
pub fn read_password(mut stdin: impl BufRead) -> Result<String, AdminError> {
    let mut line = String::new();
    stdin.read_line(&mut line).map_err(|error| AdminError::Internal(format!("stdin: {error}")))?;
    let password = line.strip_suffix('\n').unwrap_or(&line);
    Ok(password.strip_suffix('\r').unwrap_or(password).to_owned())
}

/// Sets the password of the account `name` and ends all its sessions.
pub async fn reset_password(state: &AppState, name: &str, password: String) -> Result<Account, AdminError> {
    let account = find(state, name).await?;
    check_password("password", &password).map_err(|error| AdminError::Refused(error.to_string()))?;
    super::check_strength(&account.name, &password)?;
    super::set_password(state, &account.id, password).await?;
    super::end_sessions(state, &account.id).await?;
    tracing::info!(account = %account.id, "password reset by an admin");
    Ok(account)
}

/// Deletes the account `name` (its sessions end with it).
pub async fn delete_account(state: &AppState, name: &str) -> Result<Account, AdminError> {
    let account = find(state, name).await?;
    super::delete_account(state, &account.id).await?;
    Ok(account)
}

/// Marks the email of the account `name` verified.
pub async fn verify_email(state: &AppState, name: &str) -> Result<Account, AdminError> {
    let account = find(state, name).await?;
    sqlx::query("UPDATE accounts SET email_verified = true WHERE id = $1")
        .bind(account.id.as_str())
        .execute(&state.db)
        .await
        .map_err(|error| AdminError::Internal(format!("database: {error}")))?;
    tracing::info!(account = %account.id, "email verified by an admin");
    Ok(Account { email_verified: true, ..account })
}

async fn find(state: &AppState, name: &str) -> Result<Account, AdminError> {
    super::find_by_name(state, name).await?.ok_or_else(|| AdminError::NoSuchAccount(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn commands_parse() {
        assert_eq!(Command::parse(&args("reset-password Max")).unwrap(), Command::ResetPassword { name: "Max".into() });
        assert_eq!(Command::parse(&args("delete-account Max")).unwrap(), Command::DeleteAccount { name: "Max".into() });
        assert_eq!(Command::parse(&args("verify-email Max")).unwrap(), Command::VerifyEmail { name: "Max".into() });
        for bad in ["", "reset-password", "reset-password Max hunter2", "rename Max"] {
            assert!(matches!(Command::parse(&args(bad)), Err(AdminError::Usage(_))), "{bad}");
        }
    }

    #[test]
    fn the_password_is_the_first_line() {
        assert_eq!(read_password(&b"battery staple\r\nmore\n"[..]).unwrap(), "battery staple");
        assert_eq!(read_password(&b"no line end"[..]).unwrap(), "no line end");
        assert_eq!(read_password(&b""[..]).unwrap(), "");
    }
}
