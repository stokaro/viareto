//! Boa: written in Rust.

use std::future::Future as _;
use std::pin::pin;
use std::task::{Context as Task, Poll, Waker};
use std::time::Instant;

use boa_engine::error::{EngineError, RuntimeLimitError};
use boa_engine::{
    Context, JsArgs as _, JsError, JsResult, JsValue, NativeFunction, Script, Source, js_string,
};

use crate::{INTERFACE, Input, Output, body, host};

/// Boa has no clock that stops a script. It can hand over the control
/// between two steps of the script itself, but not while a function of the
/// engine calls the script back. Only the count of the loops works there.
const LOOPS: u64 = 1_000_000;

pub fn run(input: Input<'_>) -> Output {
    let mut context = Context::default();
    context.runtime_limits_mut().set_loop_iteration_limit(LOOPS);
    let result = evaluate(&mut context, input);
    if Instant::now() >= input.until {
        return Output::Stopped;
    }
    match result {
        Ok(Some(json)) => Output::Done(json),
        Ok(None) => Output::Stopped,
        Err(error) if is_loop_limit(&error) => Output::Stopped,
        Err(error) => {
            let text = match error.as_opaque() {
                Some(value) => value
                    .to_string(&mut context)
                    .map(|text| text.to_std_string_escaped())
                    .unwrap_or_default(),
                None => error.to_string(),
            };
            Output::Threw(text)
        }
    }
}

fn is_loop_limit(error: &JsError) -> bool {
    matches!(
        error.as_engine(),
        Some(EngineError::RuntimeLimit(RuntimeLimitError::LoopIteration))
    )
}

fn evaluate(context: &mut Context, input: Input<'_>) -> JsResult<Option<String>> {
    let interface = context.eval(Source::from_bytes(INTERFACE))?;
    let host = NativeFunction::from_fn_ptr(call_host).to_js_function(context.realm());
    let text = |text: &str| JsValue::from(js_string!(text));
    let (id, name) = match input.app {
        Some((id, name)) => (text(id), text(name)),
        None => (JsValue::null(), JsValue::null()),
    };
    let interface = interface
        .as_callable()
        .expect("the interface is a function");
    let finish = interface.call(
        &JsValue::undefined(),
        &[host.into(), text(input.link), id, name],
        context,
    )?;

    let script = Script::parse(Source::from_bytes(&body(input.script)), None, context)?;
    {
        let mut running = pin!(script.evaluate_async_with_budget(context, 10_000));
        let mut task = Task::from_waker(Waker::noop());
        loop {
            match running.as_mut().poll(&mut task) {
                Poll::Ready(result) => {
                    result?;
                    break;
                }
                Poll::Pending if Instant::now() >= input.until => return Ok(None),
                Poll::Pending => {}
            }
        }
    }
    context.run_jobs()?;
    let finish = finish.as_callable().expect("the end is a function");
    let json = finish.call(&JsValue::undefined(), &[], context)?;
    Ok(Some(json.to_string(context)?.to_std_string_escaped()))
}

fn call_host(_: &JsValue, arguments: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let mut texts = Vec::new();
    for index in 0..arguments.len() {
        let text = arguments.get_or_undefined(index).to_string(context)?;
        texts.push(Some(text.to_std_string_escaped()));
    }
    Ok(match host::call(&texts) {
        Some(text) => js_string!(text).into(),
        None => JsValue::null(),
    })
}
