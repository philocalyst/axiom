//! A temporal call borrows its existing program and root. Histories retain only
//! invocation identity and values; this is the same expression evaluator.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemporalFunction {
    Peak,
    Low,
    Days,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TemporalWindow {
    Month,
    Year,
    Ever,
}
impl TemporalWindow {
    pub(crate) fn parse(word: &str) -> Option<Self> {
        Some(match word {
            "month" => Self::Month,
            "year" => Self::Year,
            "ever" => Self::Ever,
            _ => return None,
        })
    }
}
#[derive(Clone, Copy)]
pub struct TemporalRead<'view, 'source> {
    program: &'view ProgramView<'source>,
    pub(crate) call: u32,
    pub(crate) root: u32,
    pub(crate) function: TemporalFunction,
    pub(crate) window: TemporalWindow,
}
impl TemporalRead<'_, '_> {
    pub(crate) fn requires_history(self) -> bool {
        self.function != TemporalFunction::Days
            || !matches!(self.program.nodes[self.root as usize], Node::Resides { .. })
    }
    pub fn evaluate(self, env: &impl Environment) -> Result<Value, Error> {
        env.enter()?;
        let value = self.program.node(self.root, env, 0);
        env.leave();
        value
    }
    pub(crate) fn next_change(self, env: &impl Environment, after: Day) -> Option<Day> {
        self.program.next_change_from(self.root, env, after)
    }
    pub fn function(self) -> TemporalFunction {
        self.function
    }
    pub fn window(self) -> TemporalWindow {
        self.window
    }
    pub fn call(self) -> u32 {
        self.call
    }
    pub fn root(self) -> u32 {
        self.root
    }
}

impl<'source> ProgramView<'source> {
    pub(crate) fn temporal_read<'view>(
        &'view self,
        call: u32,
    ) -> Option<TemporalRead<'view, 'source>> {
        let Node::Call {
            name,
            args,
            index: false,
        } = &self.nodes[call as usize]
        else {
            return None;
        };
        let function = match Builtin::lookup(&self.source[name.range()])? {
            Builtin::Peak => TemporalFunction::Peak,
            Builtin::Low => TemporalFunction::Low,
            Builtin::Days => TemporalFunction::Days,
            _ => return None,
        };
        let [root, window] = args.as_slice() else {
            return None;
        };
        let Node::Name(span) = self.nodes[*window as usize] else {
            return None;
        };
        Some(TemporalRead {
            program: self,
            call,
            root: *root,
            function,
            window: TemporalWindow::parse(&self.source[span.range()])?,
        })
    }
    pub fn temporal_reads<'view>(
        &'view self,
    ) -> impl Iterator<Item = TemporalRead<'view, 'source>> + 'view {
        (0..self.nodes.len()).filter_map(|call| self.temporal_read(call as u32))
    }
}
