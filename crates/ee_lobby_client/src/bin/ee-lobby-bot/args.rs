//! The bot's command line: `--flag value` and `--switch`, no dependency.

use std::time::Duration;

pub const USAGE: &str = "\
ee-lobby-bot: a headless lobby player. Every step prints `BOT <step> ok ...` or `BOT <step> fail <why>`.

  --server URL            the lobby service (required)
  --insecure-loopback     allow http:// to 127.0.0.1 / ::1
  --name NAME             the account (required)
  --password PW           its password (default: <name>-bot-password)
  --email ADDR            the email of a new account (default: NAME@bot.example.org)
  --sign-up               create the account (an existing one is signed in to instead)
  --room NAME             join this room (waits for it to exist)
  --create-room           create the room when it does not exist
  --room-members N        wait until the room has N members
  --say TEXT              say TEXT in the room (repeatable)
  --expect-chat N         wait for N room lines from others
  --host NAME             host a game named NAME (in the room, if any)
  --join NAME             join the game named NAME (waits for it to be listed)
  --game-password PW      the game's password (host: set it; join: send it)
  --players N             the game's size; the host waits for N players (default 2)
  --ready                 set ready
  --launch                (host) launch once every player is ready
  --relay                 after the launch, open the relay: the host sends bytes to every peer on both streams and
                          checks the echo, a client echoes them
  --relay-bytes N         bytes per stream and peer (default 65536)
  --build ID --data ID    the identity the game is hosted or joined with (default: bot / bot)
  --timeout SECS          the limit on each waiting step (default 30)
  --help";

/// What the bot does, in the order of [`super::player::run`]'s steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub server: String,
    pub insecure_loopback: bool,
    pub name: String,
    pub password: String,
    pub email: Option<String>,
    pub sign_up: bool,
    pub room: Option<String>,
    pub create_room: bool,
    pub room_members: usize,
    pub say: Vec<String>,
    pub expect_chat: usize,
    pub game: Option<GameRole>,
    pub game_password: Option<String>,
    pub players: u8,
    pub ready: bool,
    pub launch: bool,
    pub relay: bool,
    pub relay_bytes: usize,
    pub build: String,
    pub data: String,
    pub timeout: Duration,
}

/// Hosting or joining, by the game's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameRole {
    Host(String),
    Join(String),
}

impl Options {
    /// Defaults for everything but the server and the account.
    pub fn new(server: &str, name: &str) -> Self {
        Self {
            server: server.to_owned(),
            insecure_loopback: false,
            name: name.to_owned(),
            password: format!("{name}-bot-password"),
            email: None,
            sign_up: false,
            room: None,
            create_room: false,
            room_members: 0,
            say: Vec::new(),
            expect_chat: 0,
            game: None,
            game_password: None,
            players: 2,
            ready: false,
            launch: false,
            relay: false,
            relay_bytes: 64 * 1024,
            build: "bot".to_owned(),
            data: "bot".to_owned(),
            timeout: Duration::from_secs(30),
        }
    }

    pub fn is_host(&self) -> bool {
        matches!(self.game, Some(GameRole::Host(_)))
    }
}

/// `Ok(None)`: `--help`.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let mut args = args.into_iter();
    let (mut server, mut name, mut password) = (None, None, None);
    let mut options = Options::new("", "");
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--help" | "-h" => return Ok(None),
            "--server" => server = Some(value()?),
            "--insecure-loopback" => options.insecure_loopback = true,
            "--name" => name = Some(value()?),
            "--password" => password = Some(value()?),
            "--email" => options.email = Some(value()?),
            "--sign-up" => options.sign_up = true,
            "--room" => options.room = Some(value()?),
            "--create-room" => options.create_room = true,
            "--room-members" => options.room_members = number(&flag, &value()?)?,
            "--say" => options.say.push(value()?),
            "--expect-chat" => options.expect_chat = number(&flag, &value()?)?,
            "--host" | "--join" if options.game.is_some() => return Err("--host and --join exclude each other".into()),
            "--host" => options.game = Some(GameRole::Host(value()?)),
            "--join" => options.game = Some(GameRole::Join(value()?)),
            "--game-password" => options.game_password = Some(value()?),
            "--players" => options.players = number(&flag, &value()?)?,
            "--ready" => options.ready = true,
            "--launch" => options.launch = true,
            "--relay" => options.relay = true,
            "--relay-bytes" => options.relay_bytes = number(&flag, &value()?)?,
            "--build" => options.build = value()?,
            "--data" => options.data = value()?,
            "--timeout" => options.timeout = Duration::from_secs(number(&flag, &value()?)?),
            _ => return Err(format!("unknown argument {flag:?}")),
        }
    }
    let name = name.ok_or("--name is required")?;
    options.server = server.ok_or("--server is required")?;
    options.password = password.unwrap_or_else(|| format!("{name}-bot-password"));
    options.name = name;
    if options.launch && !options.is_host() {
        return Err("--launch needs --host".into());
    }
    if (options.ready || options.relay) && options.game.is_none() {
        return Err("--ready and --relay need --host or --join".into());
    }
    if (options.room_members > 0 || !options.say.is_empty() || options.expect_chat > 0) && options.room.is_none() {
        return Err("--room-members, --say and --expect-chat need --room".into());
    }
    if !(2..=16).contains(&options.players) {
        return Err("--players must be 2..16".into());
    }
    Ok(Some(options))
}

fn number<T: std::str::FromStr>(flag: &str, value: &str) -> Result<T, String> {
    value.parse().map_err(|_| format!("{flag}: {value:?} is not a number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_line(line: &str) -> Result<Option<Options>, String> {
        parse(line.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn a_host_script() {
        let options = parse_line(
            "--server http://127.0.0.1:1 --insecure-loopback --name BotA --sign-up --room R --create-room \
             --room-members 2 --say hi --say there --expect-chat 1 --host G --ready --launch --relay --timeout 5",
        )
        .unwrap()
        .unwrap();
        assert_eq!(options.password, "BotA-bot-password");
        assert_eq!(options.say, ["hi", "there"]);
        assert_eq!(options.game, Some(GameRole::Host("G".into())));
        assert!(options.is_host() && options.launch && options.relay && options.create_room);
        assert_eq!((options.room_members, options.expect_chat, options.timeout), (2, 1, Duration::from_secs(5)));
    }

    #[test]
    fn refusals() {
        assert_eq!(parse_line("--help").unwrap(), None);
        for (line, why) in [
            ("--name A", "--server is required"),
            ("--server s", "--name is required"),
            ("--server s --name A --join G --launch", "--launch needs --host"),
            ("--server s --name A --ready", "--ready and --relay need --host or --join"),
            ("--server s --name A --say hi", "--room-members, --say and --expect-chat need --room"),
            ("--server s --name A --host G --join G", "--host and --join exclude each other"),
            ("--server s --name A --players 1", "--players must be 2..16"),
            ("--server s --name A --timeout x", "--timeout: \"x\" is not a number"),
            ("--server", "--server needs a value"),
            ("--nope", "unknown argument \"--nope\""),
        ] {
            assert_eq!(parse_line(line).unwrap_err(), why, "{line}");
        }
    }
}
