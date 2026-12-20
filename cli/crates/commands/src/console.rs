use sdk::ports::Callback;
use words::tr;

pub type Tab = (String, Vec<String>);

pub type Aside<'a> = dyn Fn(&dyn Console, &str) -> Option<(Vec<Tab>, usize)> + Sync + 'a;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub description: String,
}

impl Entry {
    pub fn new(name: &str, description: &str) -> Entry {
        Entry {
            name: name.to_string(),
            description: description.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Meter {
    pub title: String,
    pub window: u64,
    pub buffer: u64,
    pub slices: Vec<(String, u64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    Picked(usize),
    Closed,
    Changed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Dim,
    Bold,
    Accent,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Step {
    pub header: String,
    pub title: String,
    pub choices: Vec<String>,
    pub fills: Vec<(String, String)>,
    pub secret: bool,
    pub needs: Option<(usize, String)>,
    pub optional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filled {
    Done(Vec<String>),
    Back,
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub media_type: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Zone {
    pub name: String,
    pub offset: i64,
}

pub trait Console {
    fn signing(
        &self,
        title: &str,
        callback: &dyn Callback,
        work: &mut (dyn FnMut() + Send),
    ) -> Result<bool, String>;

    fn notice(&self, text: &str) -> Result<(), String>;

    fn brief(&self, text: &str) -> Result<(), String>;

    fn withdraw(&self) -> Result<(), String>;

    fn print(&self, text: &str) -> Result<(), String>;

    fn clear(&self) -> Result<(), String>;

    fn replay(&self, messages: &[sdk::Message], tallies: &[(usize, String)]) -> Result<(), String>;

    fn tone(&self, tone: Tone, text: &str) -> String;

    fn choose(&self, title: &str, body: &[&str], choices: &[&str])
    -> Result<Option<usize>, String>;

    fn pick(&self, title: &str, choices: &[&str]) -> Result<Option<usize>, String>;

    fn turn(
        &self,
        title: &str,
        choices: &[&str],
        turns: &[bool],
    ) -> Result<Option<(usize, isize)>, String>;

    fn watch(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String>;

    fn offer(
        &self,
        title: &str,
        body: &[&str],
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String>;

    fn text(&self, title: &str) -> Result<Option<String>, String>;

    fn secret(&self, title: &str) -> Result<Option<String>, String>;

    fn form(&self, steps: &[Step], submit: &str, back: bool) -> Result<Filled, String>;

    fn loading(&self, title: &str, text: &str, work: &mut dyn FnMut()) -> Result<(), String>;

    fn tabs(&self, tabs: Vec<Tab>, opened: usize) -> Result<bool, String>;

    fn slide(&self, title: &str, levels: &[&str], selected: usize)
    -> Result<Option<usize>, String>;

    fn fields(
        &self,
        title: &str,
        fields: &[(&str, String)],
        choices: &[&str],
    ) -> Result<Option<usize>, String>;

    fn gauge(&self, meter: &Meter) -> Vec<String>;

    fn zone(&self) -> Zone;

    fn pictures(&self) -> Vec<Picture>;

    fn menu(&self, entries: Vec<Entry>, arguments: Vec<(String, Vec<Entry>)>);

    fn mentions(&self, agents: Vec<Entry>, skills: Vec<Entry>);

    fn working(&self, work: &mut dyn FnMut()) -> Result<(), String>;

    fn working_beside(&self, work: &mut dyn FnMut(), _aside: &Aside) -> Result<(), String> {
        self.working(work)
    }

    fn quietly(&self, work: &mut dyn FnMut()) -> Result<(), String> {
        work();
        Ok(())
    }

    fn suggest(&self, next: &str) -> Result<(), String>;

    fn moved(&self, mode: usize) -> Result<(), String>;

    fn code(
        &self,
        code: &str,
        choices: &[&str],
        changed: &mut dyn FnMut() -> bool,
    ) -> Result<Seen, String>;

    fn edit(&self, path: &str) -> Result<String, String> {
        Err(tr!(
            "this screen cannot open an editor; open {} by hand",
            path
        ))
    }

    fn copy(&self, _text: &str) -> Result<(), String> {
        Err(tr!("this screen cannot copy; select the text instead").to_string())
    }

    fn note(&self, _did: &str, _fields: &[(&str, &str)]) {}

    fn reveal(&self, folder: &str) -> Result<(), String> {
        Err(tr!(
            "this screen cannot open a folder; open {} by hand",
            folder
        ))
    }
}
