//! Each match owns the same single-game runtime as the web worker. Keep
//! its globals, startup paths and clock isolated from the running lobby.
use crate::iced_ui::hud::remote::{Envelope, Presentation, Query};
use crate::{iced_ui::random_map::selection::NewGame, match_worker::Match};
use ee_match_api::{Request, Response};
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
};

pub(super) struct Simulation(Child);

impl Simulation {
    pub(super) fn new(start: NewGame, seat: u8) -> Result<Self, String> {
        let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let child = command
            .arg("--match-worker")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| format!("Could not start local match: {e}"))?;
        let mut sim = Self(child);
        sim.write(&Match {
            start: Some(start),
            seat: Some(seat),
            language: Some(ee_base::util::strings::active_tag().to_owned()),
        })?;
        Ok(sim)
    }

    fn write(&mut self, message: &impl serde::Serialize) -> Result<(), String> {
        let input = self.0.stdin.as_mut().ok_or("Game closed")?;
        let mut bytes = serde_json::to_vec(message).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        input.write_all(&bytes).map_err(|e| format!("Could not send local orders: {e}"))
    }

    fn read(&mut self) -> Result<Vec<u8>, String> {
        let output = self.0.stdout.as_mut().ok_or("Game closed")?;
        let mut length = [0; 4];
        output.read_exact(&mut length).map_err(|e| format!("Local game stopped: {e}"))?;
        let length = u32::from_le_bytes(length) as usize;
        if length > 128 << 20 {
            return Err("Invalid local game frame".into());
        }
        let mut bytes = vec![0; length];
        output.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        Ok(bytes)
    }

    pub(super) fn step(&mut self, request: Request) -> Result<(Response, Vec<u8>), String> {
        self.exchange(&request)
    }

    pub(super) fn interface(&mut self, query: Query) -> Result<Presentation, String> {
        let (mut response, bytes): (Envelope<Presentation>, _) = self.exchange(&Envelope { interface: query })?;
        response.interface.model_bytes = bytes;
        Ok(response.interface)
    }

    fn exchange<T: serde::de::DeserializeOwned>(
        &mut self,
        request: &impl serde::Serialize,
    ) -> Result<(T, Vec<u8>), String> {
        self.write(request)?;
        let bytes = self.read()?;
        let reply = serde_json::from_slice(&bytes).map_err(|e| {
            #[derive(serde::Deserialize)]
            struct Failure {
                error: String,
            }
            serde_json::from_slice::<Failure>(&bytes).map_or_else(|_| e.to_string(), |failure| failure.error)
        })?;
        Ok((reply, self.read()?))
    }
}

impl Drop for Simulation {
    fn drop(&mut self) {
        self.0.stdin.take();
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
