//! Runs the users' link transformation scripts.
//!
//! The scripts are JavaScript and run in QuickJS. Each run has an engine of
//! its own, so nothing a script leaves behind reaches the next link. A
//! script gets the link, the source app and the classes for links; it has no
//! files, no network, no processes and no timers. `docs/scripts.md` describes
//! what a script sees, `docs/decisions/script-engine.md` why it is QuickJS.
//!
//! This is the only crate that knows the engine.

mod host;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};

use rquickjs::context::{EvalOptions, intrinsic};
use rquickjs::function::{Func, Rest};
use rquickjs::{Context, Ctx, Error, Function, Runtime, Value};
use viareto_core::ports::{ScriptEngine, ScriptError, ScriptInput, ScriptOutput};
use viareto_core::request::{Confidence, SourceApp};
use viareto_core::say;

use host::Console;

/// What one script may take.
const MEMORY: usize = 64 << 20;
const STACK: usize = 512 << 10;
/// The thread has more than the script may use, for the engine itself.
const THREAD_STACK: usize = 4 << 20;
/// How long the engine may take to notice the deadline.
const GRACE: Duration = Duration::from_millis(250);

/// Defines what a script sees.
const INTERFACE: &str = include_str!("interface.js");

/// The engine for the users' scripts.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scripts;

impl ScriptEngine for Scripts {
    fn run(&self, input: ScriptInput<'_>) -> ScriptOutput {
        let console = Console::default();
        let task = Task {
            script: input.script.to_owned(),
            link: input.link.as_str().to_owned(),
            app: input.source.cloned(),
            console: console.clone(),
            until: Instant::now() + input.deadline,
        };
        let language = viareto_core::text::language();
        let (sender, receiver) = channel();
        let started = thread::Builder::new()
            .name("script".to_owned())
            .stack_size(THREAD_STACK)
            .spawn(move || {
                // Nobody listens after the grace.
                let _ = sender.send(viareto_core::text::speaking(language, || run(&task)));
            });
        if let Err(error) = started {
            return ScriptOutput::failed(ScriptError::Threw(error.to_string()));
        }
        // The engine stops the script by itself. If it ever does not, the
        // link has to open all the same.
        let link = receiver
            .recv_timeout(input.deadline + GRACE)
            .unwrap_or(Err(ScriptError::TimedOut));
        ScriptOutput {
            link,
            console: console.take(),
        }
    }
}

struct Task {
    script: String,
    link: String,
    app: Option<SourceApp>,
    console: Console,
    until: Instant,
}

fn run(task: &Task) -> Result<String, ScriptError> {
    let is_late = Rc::new(Cell::new(false));
    let result = in_engine(task, &is_late);
    if is_late.get() {
        return Err(ScriptError::TimedOut);
    }
    result.map_err(ScriptError::Threw)
}

/// Returns the link that the script left, or what went wrong.
fn in_engine(task: &Task, is_late: &Rc<Cell<bool>>) -> Result<String, String> {
    let failed = |error: Error| error.to_string();
    let runtime = Runtime::new().map_err(failed)?;
    runtime.set_memory_limit(MEMORY);
    runtime.set_max_stack_size(STACK);
    let late = is_late.clone();
    let until = task.until;
    runtime.set_interrupt_handler(Some(Box::new(move || {
        late.set(late.get() || Instant::now() >= until);
        late.get()
    })));
    // The whole language, without the clock for measurements.
    let context = Context::builder()
        .with::<intrinsic::Date>()
        .with::<intrinsic::Eval>()
        .with::<intrinsic::RegExpCompiler>()
        .with::<intrinsic::RegExp>()
        .with::<intrinsic::Json>()
        .with::<intrinsic::Proxy>()
        .with::<intrinsic::MapSet>()
        .with::<intrinsic::TypedArrays>()
        .with::<intrinsic::Promise>()
        .with::<intrinsic::WeakRef>()
        .build(&runtime)
        .map_err(failed)?;
    context.with(|ctx| evaluate(&ctx, task).map_err(|error| message(&ctx, &error)))
}

fn evaluate(ctx: &Ctx<'_>, task: &Task) -> rquickjs::Result<String> {
    let interface: Function<'_> = ctx.eval_with_options(INTERFACE, options("viareto.js"))?;
    let console = task.console.clone();
    let host =
        Func::from(move |arguments: Rest<Option<String>>| host::call(&arguments.0, &console));
    let app = task.app.as_ref();
    let id = app.map(|app| app.id.as_str());
    let name = app.map(|app| app.name.as_str());
    let is_certain = app.is_some_and(|app| app.confidence == Confidence::Certain);
    let finish: Function<'_> = interface.call((host, task.link.as_str(), id, name, is_certain))?;
    // The body of a function may return early. It starts in the first line,
    // which keeps the lines of its errors right.
    let script = format!("(function () {{ {}\n}})()", task.script);
    ctx.eval_with_options::<Value<'_>, _>(script, options("script.js"))?;
    // A promise that fails is not an error here. A job breaks only when the
    // memory or the time is over.
    if let Err(error) = ctx.drain_jobs() {
        return Err(ctx.throw(error.into_value(ctx)?));
    }
    finish.call(())
}

fn options(name: &str) -> EvalOptions {
    let mut options = EvalOptions::default();
    // Old scripts rely on the rules from before the strict mode.
    options.strict = false;
    options.filename = Some(name.to_owned());
    options
}

/// The text of what the script threw. For an error, with the line.
fn message(ctx: &Ctx<'_>, error: &Error) -> String {
    if !error.is_exception() {
        return error.to_string();
    }
    let thrown = ctx.catch();
    let line = thrown
        .as_object()
        .and_then(|error| error.get::<_, Option<String>>("stack").ok().flatten())
        .and_then(|stack| line(&stack));
    // A script can make an error whose text throws again.
    let text = ctx
        .globals()
        .get::<_, Function<'_>>("String")
        .and_then(|string| string.call::<_, String>((thrown,)))
        .unwrap_or_else(|_| say!("console-unknown"));
    match line {
        Some(line) => say!("console-line", text = text, line = line),
        None => text,
    }
}

/// The line in the script, from the first entry of the stack that is in it.
fn line(stack: &str) -> Option<u32> {
    let (_, place) = stack.split_once("script.js:")?;
    place
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()
}
