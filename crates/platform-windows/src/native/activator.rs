//! Hears from Windows what the user pressed in a notice.
//!
//! The event of a notice says the same, but only the call to this object comes
//! with the right to bring a window to the front.

use std::ffi::c_void;

use windows::Win32::Foundation::{CLASS_E_NOAGGREGATION, E_POINTER};
use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CoRegisterClassObject, CoRevokeClassObject, IClassFactory,
    IClassFactory_Impl, REGCLS_MULTIPLEUSE,
};
use windows::Win32::UI::Notifications::{
    INotificationActivationCallback, INotificationActivationCallback_Impl,
    NOTIFICATION_USER_INPUT_DATA,
};
use windows_core::{BOOL, GUID, IUnknown, Interface as _, PCWSTR, Ref, Result, implement_decl};

/// The name of the class. The registration has it too.
const CLASS: GUID = GUID::from_u128(0x6f1f3c0e_6d0b_4a53_9d57_3b8a1c9f2e64);

type Answer = fn(String);

implement_decl! {
    impl Activator as Activator_Impl: [INotificationActivationCallback]
}

struct Activator(Answer);

impl INotificationActivationCallback_Impl for Activator_Impl {
    fn Activate(
        &self,
        _: &PCWSTR,
        arguments: &PCWSTR,
        _: *const NOTIFICATION_USER_INPUT_DATA,
        _: u32,
    ) -> Result<()> {
        let arguments = match arguments.is_null() {
            true => String::new(),
            // SAFETY: Windows gives a text that ends with a zero and lives
            // until the call returns.
            false => unsafe { arguments.to_hstring() }.to_string_lossy(),
        };
        (self.0)(arguments);
        Ok(())
    }
}

implement_decl! {
    impl Factory as Factory_Impl: [IClassFactory]
}

struct Factory(Answer);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<'_, IUnknown>,
        interface: *const GUID,
        object: *mut *mut c_void,
    ) -> Result<()> {
        if object.is_null() {
            return Err(E_POINTER.into());
        }
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let activator: INotificationActivationCallback = Activator(self.0).into();
        // SAFETY: the caller gives the name of an interface and a place for
        // the object.
        unsafe { activator.query(interface, object) }.ok()
    }

    fn LockServer(&self, _: BOOL) -> Result<()> {
        Ok(())
    }
}

/// The class, as long as this lives.
#[derive(Debug)]
pub struct Registered(u32);

/// `answer` gets what is in the notice for the place that the user pressed. It
/// is called on this thread, which has to look at its messages.
pub fn register(answer: Answer) -> Result<Registered> {
    let factory: IClassFactory = Factory(answer).into();
    // SAFETY: the thread has COM. The system counts the reference to the
    // object until it is told to forget it.
    unsafe {
        CoRegisterClassObject(&CLASS, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)
    }
    .map(Registered)
}

impl Drop for Registered {
    fn drop(&mut self) {
        // SAFETY: the number is from the registration, and used once.
        let _ = unsafe { CoRevokeClassObject(self.0) };
    }
}
