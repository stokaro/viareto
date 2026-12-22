//! JavaScriptCore of macOS through its public C interface. It has no call
//! that stops a script or limits its memory.

use std::ffi::{CString, c_char, c_int, c_void};
use std::ptr::{null, null_mut};
use std::time::Instant;

use crate::{INTERFACE, Input, Output, body, host};

type Context = *mut c_void;
type Value = *const c_void;
type Text = *mut c_void;
type Callback =
    unsafe extern "C" fn(Context, Value, Value, usize, *const Value, *mut Value) -> Value;

#[link(name = "JavaScriptCore", kind = "framework")]
unsafe extern "C" {
    fn JSGlobalContextCreate(class: *mut c_void) -> Context;
    fn JSGlobalContextRelease(context: Context);
    fn JSStringCreateWithUTF8CString(text: *const c_char) -> Text;
    fn JSStringGetMaximumUTF8CStringSize(text: Text) -> usize;
    fn JSStringGetUTF8CString(text: Text, buffer: *mut c_char, size: usize) -> usize;
    fn JSStringRelease(text: Text);
    fn JSEvaluateScript(
        context: Context,
        script: Text,
        this: Value,
        source: Text,
        line: c_int,
        thrown: *mut Value,
    ) -> Value;
    fn JSObjectMakeFunctionWithCallback(context: Context, name: Text, call: Callback) -> Value;
    fn JSObjectCallAsFunction(
        context: Context,
        function: Value,
        this: Value,
        count: usize,
        arguments: *const Value,
        thrown: *mut Value,
    ) -> Value;
    fn JSValueMakeString(context: Context, text: Text) -> Value;
    fn JSValueMakeNull(context: Context) -> Value;
    fn JSValueToStringCopy(context: Context, value: Value, thrown: *mut Value) -> Text;
    fn JSValueProtect(context: Context, value: Value);
}

pub fn run(input: Input<'_>) -> Output {
    // SAFETY: every value is used with the context it came from, before the
    // context is released, and `end` is protected from the collector.
    unsafe {
        let context = JSGlobalContextCreate(null_mut());
        let output = evaluate(context, input).unwrap_or_else(Output::Threw);
        JSGlobalContextRelease(context);
        if Instant::now() >= input.until {
            return Output::Stopped;
        }
        output
    }
}

unsafe fn evaluate(context: Context, input: Input<'_>) -> Result<Output, String> {
    unsafe {
        let interface = script(context, INTERFACE)?;
        let name = text("host");
        let host = JSObjectMakeFunctionWithCallback(context, name, call_host);
        JSStringRelease(name);
        let (id, name) = input.app.unzip();
        let arguments = [
            host,
            value(context, Some(input.link)),
            value(context, id),
            value(context, name),
        ];
        let finish = call(context, interface, &arguments)?;
        JSValueProtect(context, finish);
        script(context, &body(input.script))?;
        let json = call(context, finish, &[])?;
        Ok(Output::Done(string(context, json).unwrap_or_default()))
    }
}

unsafe fn text(from: &str) -> Text {
    let from = CString::new(from).unwrap_or_default();
    unsafe { JSStringCreateWithUTF8CString(from.as_ptr()) }
}

unsafe fn value(context: Context, from: Option<&str>) -> Value {
    unsafe {
        let Some(from) = from else {
            return JSValueMakeNull(context);
        };
        let from = text(from);
        let value = JSValueMakeString(context, from);
        JSStringRelease(from);
        value
    }
}

unsafe fn string(context: Context, value: Value) -> Option<String> {
    unsafe {
        let copy = JSValueToStringCopy(context, value, null_mut());
        if copy.is_null() {
            return None;
        }
        let mut buffer = vec![0_u8; JSStringGetMaximumUTF8CStringSize(copy)];
        let size = JSStringGetUTF8CString(copy, buffer.as_mut_ptr().cast(), buffer.len());
        JSStringRelease(copy);
        buffer.truncate(size.saturating_sub(1));
        String::from_utf8(buffer).ok()
    }
}

unsafe fn script(context: Context, script: &str) -> Result<Value, String> {
    unsafe {
        let script = text(script);
        let mut thrown = null();
        let value = JSEvaluateScript(context, script, null(), null_mut(), 1, &mut thrown);
        JSStringRelease(script);
        result(context, value, thrown)
    }
}

unsafe fn call(context: Context, function: Value, arguments: &[Value]) -> Result<Value, String> {
    unsafe {
        let mut thrown = null();
        let value = JSObjectCallAsFunction(
            context,
            function,
            null(),
            arguments.len(),
            arguments.as_ptr(),
            &mut thrown,
        );
        result(context, value, thrown)
    }
}

unsafe fn result(context: Context, value: Value, thrown: Value) -> Result<Value, String> {
    if thrown.is_null() {
        return Ok(value);
    }
    Err(unsafe { string(context, thrown) }.unwrap_or_default())
}

unsafe extern "C" fn call_host(
    context: Context,
    _: Value,
    _: Value,
    count: usize,
    arguments: *const Value,
    _: *mut Value,
) -> Value {
    // SAFETY: the engine passes `count` values of this context.
    unsafe {
        let texts: Vec<Option<String>> = (0..count)
            .map(|index| string(context, *arguments.add(index)))
            .collect();
        value(context, host::call(&texts).as_deref())
    }
}
