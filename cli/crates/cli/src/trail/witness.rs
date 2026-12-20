use super::Trail;
use sdk::front::Request;
use sdk::{Answer, Front, Question, Show};

pub struct Witness<'a> {
    pub front: &'a dyn Front,
    pub trail: &'a Trail,
}

impl Front for Witness<'_> {
    fn show(&self, event: &Show) {
        self.front.show(event);
    }

    fn approve(&self, request: &Request) -> Answer {
        let answer = self.front.approve(request);
        self.trail.approved(request, answer);
        answer
    }

    fn ask(&self, questions: &[Question]) -> Option<Vec<Vec<String>>> {
        let answer = self.front.ask(questions);
        self.trail.answered(questions, answer.as_ref());
        answer
    }

    fn cancelled(&self) -> bool {
        self.front.cancelled()
    }

    fn attended(&self) -> bool {
        self.front.attended()
    }

    fn stopped(&self, id: &str) -> bool {
        self.front.stopped(id)
    }

    fn heard(&self, id: &str) -> Option<String> {
        self.front.heard(id)
    }
}
