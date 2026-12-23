use crate::{Device, Source, backend::Result};
use std::{marker::PhantomData, rc::Rc};
use wasapi::{DeviceEnumerator, Direction};

mod wasapi_loopback;
mod wasapi_process;

pub(crate) use wasapi_loopback::capture;
pub(crate) use wasapi_process::{capture_process, enumerate_sessions};

/// Initialized on a dedicated worker before using any audio API. !Send and
/// !Sync ensure teardown always occurs on the initializing thread.
pub(crate) struct Apartment(PhantomData<Rc<()>>);

impl Apartment {
    pub fn new() -> Result<Self> {
        wasapi::initialize_mta().ok()?;
        Ok(Self(PhantomData))
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: new only succeeds after a successful CoInitializeEx. All WASAPI
        // handles are scoped inside the apartment lifetime on this same thread.
        unsafe { wasapi::deinitialize() };
    }
}

pub(crate) fn enumerate_outputs(devices: &mut Vec<Device>) -> Result<()> {
    let outputs = DeviceEnumerator::new()?.get_device_collection(Direction::Render)?;
    for endpoint in (&outputs).into_iter().flatten() {
        if let (Ok(id), Ok(name)) = (endpoint.get_id(), endpoint.get_friendlyname()) {
            let channels = endpoint
                .get_iaudioclient()
                .ok()
                .and_then(|c| c.get_mixformat().ok())
                .map(|w| w.get_nchannels());
            let mut dev = Device::new(format!("Output · {name}"), Source::Loopback(Some(id)));
            if let Some(ch) = channels {
                dev = dev.with_channels(ch);
            }
            devices.push(dev);
        }
    }
    Ok(())
}
