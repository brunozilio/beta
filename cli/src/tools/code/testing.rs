use json::Value;
use sdk::ports::Process;
use sdk::{Calls, Image, Output, Tool};
use std::sync::{Arc, Mutex};

pub(crate) struct Talk {
    said: Mutex<Vec<Vec<u8>>>,
    wrote: Arc<Mutex<Vec<String>>>,
}

impl Talk {
    pub(crate) fn saying(chunks: &[&str]) -> (Talk, Arc<Mutex<Vec<String>>>) {
        let wrote = Arc::new(Mutex::new(Vec::new()));
        let talk = Talk {
            said: Mutex::new(
                chunks
                    .iter()
                    .map(|chunk| chunk.as_bytes().to_vec())
                    .collect(),
            ),
            wrote: Arc::clone(&wrote),
        };
        (talk, wrote)
    }
}

impl Process for Talk {
    fn write(&self, bytes: &[u8]) -> Result<(), String> {
        let text = String::from_utf8_lossy(bytes).to_string();
        self.wrote.lock().unwrap().push(text);
        Ok(())
    }

    fn read(&self, _wait_ms: u64) -> Result<Vec<u8>, String> {
        let mut said = self.said.lock().unwrap();
        match said.is_empty() {
            true => Ok(Vec::new()),
            false => Ok(said.remove(0)),
        }
    }
}

#[derive(Default)]
pub(crate) struct Lent {
    pub(crate) asked: Mutex<Vec<(String, String)>>,
}

impl Calls for Lent {
    fn tools(&self) -> Vec<&dyn Tool> {
        Vec::new()
    }

    fn call(&self, calls: &[(String, Value)]) -> Vec<Result<Output, String>> {
        let mut asked = self.asked.lock().unwrap();
        calls
            .iter()
            .map(|(name, input)| {
                asked.push((name.clone(), input.to_json()));
                match name.as_str() {
                    "Bash" => Err("exit status 1:\nno".to_string()),
                    "Desktop" => Ok(Output {
                        text: "seen".to_string(),
                        images: vec![Image {
                            media_type: "image/png".to_string(),
                            data: input.to_json(),
                        }],
                    }),
                    _ => Ok(Output::from(format!("{name} said"))),
                }
            })
            .collect()
    }
}
