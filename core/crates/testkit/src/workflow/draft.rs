use sdk::workflow::{At, Case, Condition, Definition, Join, Kind, MAX_TRANSITIONS, Node, Policy};

pub struct Draft {
    definition: Definition,
}

pub fn workflow(name: &str) -> Draft {
    Draft {
        definition: Definition {
            name: name.to_string(),
            version: 1,
            start: String::new(),
            nodes: Vec::new(),
            max_transitions: MAX_TRANSITIONS,
        },
    }
}

impl Draft {
    pub fn version(mut self, version: u32) -> Self {
        self.definition.version = version;
        self
    }

    pub fn start(mut self, id: &str) -> Self {
        self.definition.start = id.to_string();
        self
    }

    pub fn max_transitions(mut self, limit: u64) -> Self {
        self.definition.max_transitions = limit;
        self
    }

    pub fn node(mut self, id: &str, kind: Kind) -> Self {
        if self.definition.start.is_empty() {
            self.definition.start = id.to_string();
        }
        self.definition.nodes.push(Node {
            id: id.to_string(),
            kind,
            next: None,
        });
        self
    }

    pub fn next(mut self, id: &str) -> Self {
        if let Some(last) = self.definition.nodes.last_mut() {
            last.next = Some(id.to_string());
        }
        self
    }

    pub fn step(self, id: &str) -> Self {
        self.node(id, Kind::step())
    }

    pub fn chain(self, ids: &[&str]) -> Self {
        let mut draft = self;
        for (index, id) in ids.iter().enumerate() {
            draft = draft.step(id);
            if let Some(next) = ids.get(index + 1) {
                draft = draft.next(next);
            }
        }
        draft
    }

    pub fn policy(self, policy: Policy) -> Self {
        self.with_step(|chosen, _, _| *chosen = policy)
    }

    pub fn undo(self, id: &str) -> Self {
        self.with_step(|_, undo, _| *undo = Some(id.to_string()))
    }

    pub fn on_error(self, id: &str) -> Self {
        self.with_step(|_, _, on_error| *on_error = Some(id.to_string()))
    }

    pub fn parallel(self, id: &str, branches: &[&str], join: Join) -> Self {
        let branches = branches
            .iter()
            .map(|branch| (*branch).to_string())
            .collect();
        self.node(id, Kind::Parallel { branches, join })
    }

    pub fn branch(self, id: &str, cases: Vec<(Condition, &str)>, otherwise: Option<&str>) -> Self {
        let cases = cases.into_iter().map(|(when, to)| Case {
            when,
            to: to.to_string(),
        });
        let kind = Kind::Branch {
            cases: cases.collect(),
            otherwise: otherwise.map(str::to_string),
        };
        self.node(id, kind)
    }

    pub fn sleep(self, id: &str, duration: u64) -> Self {
        self.node(id, Kind::Sleep { duration })
    }

    pub fn until(self, id: &str, at: At) -> Self {
        self.node(id, Kind::Until { at })
    }

    pub fn signal(self, id: &str, name: &str, timeout: Option<u64>) -> Self {
        let name = name.to_string();
        self.node(id, Kind::Signal { name, timeout })
    }

    pub fn sub(self, id: &str, workflow: &str, version: u32) -> Self {
        let workflow = workflow.to_string();
        let on_error = None;
        self.node(
            id,
            Kind::Sub {
                workflow,
                version,
                on_error,
            },
        )
    }

    pub fn build(self) -> Definition {
        self.definition
    }

    fn with_step(
        mut self,
        change: impl FnOnce(&mut Policy, &mut Option<String>, &mut Option<String>),
    ) -> Self {
        let last = self.definition.nodes.last_mut().map(|node| &mut node.kind);
        match last {
            Some(Kind::Step {
                policy,
                undo,
                on_error,
            }) => change(policy, undo, on_error),
            Some(Kind::Sub { on_error, .. }) => change(&mut Policy::default(), &mut None, on_error),
            _ => {}
        }
        self
    }
}
