use crate::nested::Nested;
use crate::run::{Control, Job, Ran};
use json::Value;
use sdk::front::Request;
use sdk::{Answer, Attempt, Block, Decision, Output, Past, Show, Tool};

const LONGEST_RESULT: usize = 60_000;
const CANCELLED: &str = "the person cancelled before this call ran";
const DECLINED: &str = "the person declined this call; ask what to do instead";
const UNCONFIRMED: &str = "only the person can allow this call and no one can in this run; leave it out and say what it needed";
const UNATTENDED: &str = "this call needs the person's approval and no one can give it in this run; do the work without it, or finish and say what it needed";

pub(crate) struct Call {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) input: Value,
}

pub(crate) struct Ready<'t> {
    tool: &'t dyn Tool,
    preview: Option<String>,
    allowed: Result<(), String>,
    started_ms: i64,
    whole: bool,
}

fn capped(text: &str) -> String {
    sdk::cut(text, LONGEST_RESULT, "ask for a smaller piece")
}

impl Ready<'_> {
    pub(crate) fn run(&self, job: &Job, call: &Call) -> Result<Output, String> {
        self.allowed.clone()?;
        match self.whole {
            true => self.tool.run_whole(job.ctx, &call.input),
            false => self.tool.run_output(job.ctx, &call.input),
        }
    }

    fn run_calling(
        &self,
        job: &Job,
        call: &Call,
        control: &mut dyn Control,
    ) -> Result<Output, String> {
        if !self.tool.calls_tools() {
            return self.run(job, call);
        }
        self.allowed.clone()?;
        let nested = Nested::new(job, control, &call.name);
        let outcome = self.tool.run_calling(job.ctx, &call.input, &nested);
        nested.noted(outcome)
    }
}

impl<'j> Job<'j> {
    pub(crate) fn attempt(
        &self,
        call: &Call,
        control: &mut dyn Control,
        whole: bool,
    ) -> Result<Output, String> {
        self.ready(call, control, whole).and_then(|ready| {
            let outcome = ready.run_calling(self, call, control);
            self.finish(call, &ready, outcome, control)
        })
    }

    pub(crate) fn concurrent(&self, call: &Call) -> bool {
        self.tool(&call.name)
            .is_ok_and(|tool| tool.read_only_for(&call.input) && !tool.calls_tools())
    }

    pub(crate) fn ready(
        &self,
        call: &Call,
        control: &mut dyn Control,
        whole: bool,
    ) -> Result<Ready<'j>, String> {
        if self.ctx.front.cancelled() {
            return Err(CANCELLED.to_string());
        }
        let name = call.name.as_str();
        let tool = self.tool(name)?;
        let valid = tool.schema().validate(&call.input);
        valid.map_err(|error| format!("the arguments of {name} are invalid: {error}"))?;
        let files = self.ctx.files;
        let root = files.real(self.ctx.root);
        let real = |path: &String| match path.starts_with(['/', '~']) {
            true => files.real(path),
            false => files.real(&format!("{root}/{path}")),
        };
        let paths: Vec<String> = tool
            .paths_in(self.ctx, &call.input)
            .iter()
            .map(real)
            .collect();
        let preview = tool.preview(self.ctx, &call.input);
        let attempt = Attempt {
            tool: name,
            args: &call.input,
            read_only: tool.read_only_for(&call.input),
            edits: tool.edits() && !paths.is_empty(),
            paths: &paths,
            root: &root,
            files,
            skill: tool.skill(),
        };
        self.ctx.front.show(&Show::Call {
            name,
            args: &call.input,
            preview: preview.as_deref(),
        });
        let allowed = self.permit(&attempt, preview.as_deref(), control);
        Ok(Ready {
            tool,
            preview,
            allowed,
            started_ms: self.ctx.clock.now_ms(),
            whole,
        })
    }

    pub(crate) fn finish(
        &self,
        call: &Call,
        ready: &Ready,
        outcome: Result<Output, String>,
        control: &mut dyn Control,
    ) -> Result<Output, String> {
        let name = call.name.as_str();
        let (ok, text) = match &outcome {
            Ok(output) => (true, output.text.as_str()),
            Err(text) => (false, text.as_str()),
        };
        self.ctx.front.show(&Show::Result {
            name,
            ok,
            text,
            preview: ready.preview.as_deref(),
        });
        control.ran(&Ran {
            id: &call.id,
            tool: name,
            args: &call.input,
            ok,
            text,
            started_ms: ready.started_ms,
        });
        let past = Past {
            tool: name.to_string(),
            args: call.input.to_json(),
            ok,
        };
        let Some(extra) = control.after(past, text) else {
            return outcome;
        };
        let joined = format!("{text}\n\n{extra}");
        match outcome {
            Ok(output) => Ok(Output {
                text: joined,
                images: output.images,
            }),
            Err(_) => Err(joined),
        }
    }

    fn tool(&self, name: &str) -> Result<&'j dyn Tool, String> {
        let found = self.tools.iter().find(|tool| tool.name() == name);
        found.copied().ok_or_else(|| {
            let known: Vec<&str> = self.tools.iter().map(|tool| tool.name()).collect();
            format!(
                "there is no tool named {name}; use one of: {}",
                known.join(", ")
            )
        })
    }

    fn permit(
        &self,
        attempt: &Attempt,
        preview: Option<&str>,
        control: &mut dyn Control,
    ) -> Result<(), String> {
        match control.judge(attempt) {
            Decision::Allow => Ok(()),
            Decision::Deny(reason) => Err(reason),
            Decision::Ask if !self.ctx.front.attended() => Err(UNATTENDED.to_string()),
            Decision::Ask => {
                let request = Request {
                    tool: attempt.tool,
                    args: attempt.args,
                    preview,
                    warning: None,
                };
                match self.ctx.front.approve(&request) {
                    Answer::Yes => Ok(()),
                    Answer::Always => {
                        control.always(attempt.tool);
                        Ok(())
                    }
                    Answer::No => Err(DECLINED.to_string()),
                }
            }
            Decision::Confirm(reason) if !self.ctx.front.attended() => {
                Err(format!("{reason}; {UNCONFIRMED}"))
            }
            Decision::Confirm(reason) => {
                let request = Request {
                    tool: attempt.tool,
                    args: attempt.args,
                    preview,
                    warning: Some(&reason),
                };
                match self.ctx.front.approve(&request) {
                    Answer::Yes | Answer::Always => Ok(()),
                    Answer::No => Err(format!("{reason}; {DECLINED}")),
                }
            }
        }
    }
}

pub(crate) fn block(call: &Call, attempted: Result<Output, String>) -> Block {
    let (content, is_error, images) = match attempted {
        Ok(output) => (output.text, false, output.images),
        Err(text) => (text, true, Vec::new()),
    };
    Block::ToolResult {
        id: call.id.clone(),
        content: capped(&content),
        is_error,
        images: (!images.is_empty()).then_some(images),
    }
}

#[cfg(test)]
mod tests {
    use super::capped;

    #[test]
    fn a_long_result_keeps_its_start_and_end_with_a_note() {
        let long = format!("{}end", "é".repeat(70_000));
        let cut = capped(&long);
        assert!(cut.chars().count() < 60_000 && cut.contains("left out here"));
        assert!(cut.contains("end\n... only the first and last lines were kept"));
    }
}
