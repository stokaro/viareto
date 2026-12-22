//! QuickJS-ng through `rquickjs`: C code, compiled by the build script.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use rquickjs::context::{EvalOptions, intrinsic};
use rquickjs::function::{Func, Rest};
use rquickjs::{Context, Ctx, Error, Function, Runtime, Value};

use crate::{INTERFACE, Input, MEMORY, Output, STACK, body, host};

pub fn run(input: Input<'_>) -> Output {
    let is_late = Rc::new(Cell::new(false));
    let result = start(input, &is_late);
    if is_late.get() || Instant::now() >= input.until {
        return Output::Stopped;
    }
    match result {
        Ok(output) => output,
        Err(error) => Output::Threw(error.to_string()),
    }
}

fn start(input: Input<'_>, is_late: &Rc<Cell<bool>>) -> rquickjs::Result<Output> {
    let runtime = Runtime::new()?;
    runtime.set_memory_limit(MEMORY);
    runtime.set_max_stack_size(STACK);
    let late = is_late.clone();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        late.set(late.get() || Instant::now() >= input.until);
        late.get()
    })));
    // Everything of the language, without the clock for measurements.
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
        .build(&runtime)?;
    context.with(|ctx| {
        let output = evaluate(&ctx, input);
        Ok(output.unwrap_or_else(|error| Output::Threw(message(&ctx, error))))
    })
}

fn evaluate(ctx: &Ctx<'_>, input: Input<'_>) -> rquickjs::Result<Output> {
    let options = || {
        let mut options = EvalOptions::default();
        options.strict = false;
        options
    };
    let interface: Function<'_> = ctx.eval_with_options(INTERFACE, options())?;
    let host = Func::from(|arguments: Rest<Option<String>>| host::call(&arguments.0));
    let (id, name) = input.app.unzip();
    let finish: Function<'_> = interface.call((host, input.link, id, name))?;
    ctx.eval_with_options::<Value<'_>, _>(body(input.script), options())?;
    // A promise that fails is not an error here. A job breaks only when the
    // memory or the time is over.
    if let Err(error) = ctx.drain_jobs() {
        return Ok(Output::Threw(error.to_string()));
    }
    Ok(Output::Done(finish.call(())?))
}

fn message(ctx: &Ctx<'_>, error: Error) -> String {
    if !error.is_exception() {
        return error.to_string();
    }
    let thrown = ctx.catch();
    // The text of an error is made by the script, so it can fail too.
    let text = ctx
        .globals()
        .get::<_, Function<'_>>("String")
        .and_then(|string| string.call::<_, String>((thrown,)));
    text.unwrap_or_else(|_| "the script failed".to_owned())
}
