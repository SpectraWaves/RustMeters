#![allow(clippy::unnecessary_cast)]

//! Synthetic native-library host smoke test; never opens audio hardware.
use std::{ffi::c_void, ptr};
use vst3::{
    ComPtr, Interface,
    Steinberg::{Vst::*, *},
};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("Pass the built VST3 binary path");
    unsafe {
        let library = libloading::Library::new(path).expect("load native library");
        #[cfg(windows)]
        let init: libloading::Symbol<unsafe extern "system" fn() -> bool> =
            library.get(b"InitDll").unwrap();
        #[cfg(windows)]
        assert!(init());
        #[cfg(target_os = "linux")]
        let init: libloading::Symbol<unsafe extern "system" fn(*mut c_void) -> bool> =
            library.get(b"ModuleEntry").unwrap();
        #[cfg(target_os = "linux")]
        assert!(init(ptr::null_mut()));
        let get: libloading::Symbol<unsafe extern "system" fn() -> *mut IPluginFactory> =
            library.get(b"GetPluginFactory").unwrap();
        let factory = ComPtr::from_raw(get()).unwrap();
        assert_eq!(factory.countClasses(), 1);
        let mut info: PClassInfo = std::mem::zeroed();
        assert_eq!(factory.getClassInfo(0, &mut info), kResultOk);
        for rate in [44100.0, 96000.0] {
            let mut object: *mut c_void = ptr::null_mut();
            assert_eq!(
                factory.createInstance(
                    info.cid.as_ptr().cast(),
                    IComponent::IID.as_ptr().cast(),
                    &mut object
                ),
                kResultOk
            );
            let component = ComPtr::<IComponent>::from_raw(object.cast()).unwrap();
            let processor = component.cast::<IAudioProcessor>().unwrap();
            assert_eq!(component.initialize(ptr::null_mut()), kResultOk);
            let mut setup = ProcessSetup {
                processMode: ProcessModes_::kRealtime as i32,
                symbolicSampleSize: SymbolicSampleSizes_::kSample32 as i32,
                maxSamplesPerBlock: 512,
                sampleRate: rate,
            };
            assert_eq!(processor.setupProcessing(&mut setup), kResultOk);
            assert_eq!(component.setActive(1), kResultOk);
            assert_eq!(processor.setProcessing(1), kResultOk);
            let mut left = [0.25_f32; 512];
            let mut right = [-0.125_f32; 512];
            let mut channels = [left.as_mut_ptr(), right.as_mut_ptr()];
            let mut input: AudioBusBuffers = std::mem::zeroed();
            input.numChannels = 2;
            input.__field0.channelBuffers32 = channels.as_mut_ptr();
            let mut output: AudioBusBuffers = std::mem::zeroed();
            output.numChannels = 2;
            output.__field0.channelBuffers32 = channels.as_mut_ptr();
            let mut data: ProcessData = std::mem::zeroed();
            data.numSamples = 512;
            data.numInputs = 1;
            data.numOutputs = 1;
            data.inputs = &mut input;
            data.outputs = &mut output;
            assert_eq!(processor.process(&mut data), kResultOk);
            assert_eq!(left, [0.25; 512]);
            assert_eq!(right, [-0.125; 512]);
            assert_eq!(processor.setProcessing(0), kResultOk);
            assert_eq!(component.setActive(0), kResultOk);
            assert_eq!(component.terminate(), kResultOk);
        }
        drop(factory);
        #[cfg(windows)]
        let exit: libloading::Symbol<unsafe extern "system" fn() -> bool> =
            library.get(b"ExitDll").unwrap();
        #[cfg(target_os = "linux")]
        let exit: libloading::Symbol<unsafe extern "system" fn() -> bool> =
            library.get(b"ModuleExit").unwrap();
        assert!(exit());
        println!("Native VST3 lifecycle and in-place passthrough passed at 44.1/96 kHz");
    }
}
