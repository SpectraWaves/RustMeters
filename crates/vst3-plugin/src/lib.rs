//! Native VST3 audio tap. The host owns all pointers passed through this ABI.
//! Audio is passed through unchanged; network I/O runs on a separate worker.
#![allow(
    non_snake_case,
    non_upper_case_globals,
    unsafe_op_in_unsafe_fn,
    clippy::collapsible_if,
    clippy::unnecessary_cast
)]
use audio_core::{Format, PacketTime};
use plugin_bridge::Bridge;
use std::{
    ffi::{c_char, c_void},
    ptr,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
    },
};
use vst3::{
    Class, ComWrapper,
    Steinberg::{Vst::*, *},
    uid,
};

const CID: TUID = uid(0xCF619D17, 0x96254A9A, 0xB26E807A, 0x64163015);
fn text8(value: &str, dst: &mut [c_char]) {
    dst.fill(0);
    let n = dst.len().saturating_sub(1);
    for (a, b) in dst.iter_mut().take(n).zip(value.bytes()) {
        *a = b as c_char;
    }
}
fn text16(value: &str, dst: &mut [TChar]) {
    dst.fill(0);
    let n = dst.len().saturating_sub(1);
    for (a, b) in dst.iter_mut().take(n).zip(value.encode_utf16()) {
        *a = b as TChar;
    }
}

struct Processor {
    rate: AtomicU32,
    channels: AtomicU32,
    tap: Mutex<Option<Bridge<()>>>,
}
impl Default for Processor {
    fn default() -> Self {
        Self {
            rate: AtomicU32::new(48000),
            channels: AtomicU32::new(2),
            tap: Mutex::new(None),
        }
    }
}
impl Processor {
    fn stop(&self) {
        if let Ok(mut tap) = self.tap.lock() {
            if let Some(tap) = tap.take() {
                let _ = tap.finish();
            }
        }
    }
}
impl Drop for Processor {
    fn drop(&mut self) {
        self.stop();
    }
}
impl Class for Processor {
    type Interfaces = (IComponent, IAudioProcessor);
}
impl IPluginBaseTrait for Processor {
    unsafe fn initialize(&self, _: *mut FUnknown) -> tresult {
        kResultOk
    }
    unsafe fn terminate(&self) -> tresult {
        self.stop();
        kResultOk
    }
}
impl IComponentTrait for Processor {
    unsafe fn getControllerClassId(&self, id: *mut TUID) -> tresult {
        if !id.is_null() {
            *id = [0; 16];
        }
        kNotImplemented
    }
    unsafe fn setIoMode(&self, _: IoMode) -> tresult {
        kResultOk
    }
    unsafe fn getBusCount(&self, media: MediaType, dir: BusDirection) -> i32 {
        i32::from(
            media == MediaTypes_::kAudio as i32
                && (dir == BusDirections_::kInput as i32 || dir == BusDirections_::kOutput as i32),
        )
    }
    unsafe fn getBusInfo(
        &self,
        media: MediaType,
        dir: BusDirection,
        index: i32,
        bus: *mut BusInfo,
    ) -> tresult {
        if index != 0 || bus.is_null() || self.getBusCount(media, dir) == 0 {
            return kInvalidArgument;
        }
        *bus = std::mem::zeroed();
        (*bus).mediaType = media;
        (*bus).direction = dir;
        (*bus).channelCount = self.channels.load(Relaxed) as i32;
        (*bus).busType = BusTypes_::kMain as i32;
        (*bus).flags = BusInfo_::BusFlags_::kDefaultActive as u32;
        text16(
            if dir == BusDirections_::kInput as i32 {
                "Input"
            } else {
                "Output"
            },
            &mut (*bus).name,
        );
        kResultOk
    }
    unsafe fn getRoutingInfo(&self, _: *mut RoutingInfo, _: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }
    unsafe fn activateBus(
        &self,
        media: MediaType,
        dir: BusDirection,
        index: i32,
        _: TBool,
    ) -> tresult {
        if index == 0 && self.getBusCount(media, dir) == 1 {
            kResultOk
        } else {
            kInvalidArgument
        }
    }
    unsafe fn setActive(&self, state: TBool) -> tresult {
        self.stop();
        if state != 0 {
            if let Ok(format) =
                Format::new(self.rate.load(Relaxed), self.channels.load(Relaxed) as u16)
            {
                // Metering failure never prevents the DAW's audio passthrough.
                if let (Ok(bridge), Ok(mut slot)) = (Bridge::discoverable(format), self.tap.lock())
                {
                    *slot = Some(bridge);
                }
            }
        }
        kResultOk
    }
    unsafe fn setState(&self, _: *mut IBStream) -> tresult {
        kResultOk
    }
    unsafe fn getState(&self, _: *mut IBStream) -> tresult {
        kResultOk
    }
}
impl IAudioProcessorTrait for Processor {
    unsafe fn setBusArrangements(
        &self,
        ins: *mut SpeakerArrangement,
        ni: i32,
        outs: *mut SpeakerArrangement,
        no: i32,
    ) -> tresult {
        if ni != 1 || no != 1 || ins.is_null() || outs.is_null() || *ins != *outs {
            return kResultFalse;
        }
        let channels = if *ins == SpeakerArr::kStereo {
            2
        } else if *ins == SpeakerArr::kMono {
            1
        } else {
            return kResultFalse;
        };
        self.channels.store(channels, Relaxed);
        kResultOk
    }
    unsafe fn getBusArrangement(
        &self,
        dir: BusDirection,
        index: i32,
        arr: *mut SpeakerArrangement,
    ) -> tresult {
        if index != 0 || arr.is_null() || self.getBusCount(MediaTypes_::kAudio as i32, dir) == 0 {
            return kInvalidArgument;
        }
        *arr = if self.channels.load(Relaxed) == 1 {
            SpeakerArr::kMono
        } else {
            SpeakerArr::kStereo
        };
        kResultOk
    }
    unsafe fn canProcessSampleSize(&self, size: i32) -> tresult {
        if size == SymbolicSampleSizes_::kSample32 as i32
            || size == SymbolicSampleSizes_::kSample64 as i32
        {
            kResultOk
        } else {
            kResultFalse
        }
    }
    unsafe fn getLatencySamples(&self) -> u32 {
        0
    }
    unsafe fn getTailSamples(&self) -> u32 {
        0
    }
    unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
        if setup.is_null() {
            return kInvalidArgument;
        }
        let setup = &*setup;
        if !setup.sampleRate.is_finite()
            || !(8000.0..=384000.0).contains(&setup.sampleRate)
            || self.canProcessSampleSize(setup.symbolicSampleSize) != kResultOk
        {
            return kInvalidArgument;
        }
        self.rate.store(setup.sampleRate.round() as u32, Relaxed);
        kResultOk
    }
    unsafe fn setProcessing(&self, _: TBool) -> tresult {
        kResultOk
    }
    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        if data.is_null() {
            return kInvalidArgument;
        }
        let d = &mut *data;
        if d.numSamples == 0 {
            return kResultOk;
        }
        if d.numSamples < 0
            || d.numInputs != 1
            || d.numOutputs != 1
            || d.inputs.is_null()
            || d.outputs.is_null()
        {
            return kInvalidArgument;
        }
        let channels = self.channels.load(Relaxed) as usize;
        let input = &*d.inputs;
        let output = &mut *d.outputs;
        if input.numChannels != channels as i32 || output.numChannels != channels as i32 {
            return kInvalidArgument;
        }
        let n = d.numSamples as usize;
        output.silenceFlags = input.silenceFlags;
        let mut guard = self.tap.try_lock().ok();
        let tap = guard.as_mut().and_then(|v| v.as_mut());
        match d.symbolicSampleSize as i64 {
            x if x == SymbolicSampleSizes_::kSample32 as i64 => passthrough(
                input.__field0.channelBuffers32,
                output.__field0.channelBuffers32,
                channels,
                n,
                input.silenceFlags,
                tap,
            ),
            x if x == SymbolicSampleSizes_::kSample64 as i64 => passthrough(
                input.__field0.channelBuffers64,
                output.__field0.channelBuffers64,
                channels,
                n,
                input.silenceFlags,
                tap,
            ),
            _ => kInvalidArgument,
        }
    }
}

trait Sample: Copy + Default {
    fn as_f32(self) -> f32;
}
impl Sample for f32 {
    fn as_f32(self) -> f32 {
        self
    }
}
impl Sample for f64 {
    fn as_f32(self) -> f32 {
        self as f32
    }
}

// Do not form overlapping Rust references: hosts commonly use in-place buffers.
unsafe fn passthrough<T: Sample>(
    ins: *mut *mut T,
    outs: *mut *mut T,
    channels: usize,
    n: usize,
    silence: u64,
    mut tap: Option<&mut Bridge<()>>,
) -> tresult {
    if ins.is_null() || outs.is_null() {
        return kInvalidArgument;
    }
    for c in 0..channels {
        if (*outs.add(c)).is_null() || ((*ins.add(c)).is_null() && silence & (1 << c) == 0) {
            return kInvalidArgument;
        }
    }
    let mut l = [0.0_f32; 256];
    let mut r = [0.0_f32; 256];
    for base in (0..n).step_by(256) {
        let count = (n - base).min(256);
        for i in 0..count {
            // Read both channels before writing, supporting in-place hosts.
            let left = if silence & 1 != 0 {
                T::default()
            } else {
                *(*ins).add(base + i)
            };
            let right = if channels == 1 {
                left
            } else if silence & 2 != 0 {
                T::default()
            } else {
                *(*ins.add(1)).add(base + i)
            };
            *(*outs).add(base + i) = left;
            if channels == 2 {
                *(*outs.add(1)).add(base + i) = right;
            }
            l[i] = left.as_f32();
            r[i] = right.as_f32();
        }
        if let Some(tap) = tap.as_deref_mut() {
            let _ = tap.process(
                &l[..count],
                (channels == 2).then_some(&r[..count]),
                PacketTime::default(),
            );
        }
    }
    kResultOk
}

struct Factory;
impl Class for Factory {
    type Interfaces = (IPluginFactory,);
}
impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        if info.is_null() {
            return kInvalidArgument;
        }
        *info = std::mem::zeroed();
        text8("SpectraWaves", &mut (*info).vendor);
        text8(
            "https://github.com/SpectraWaves/minimeters-craft",
            &mut (*info).url,
        );
        (*info).flags = PFactoryInfo_::FactoryFlags_::kUnicode as i32;
        kResultOk
    }
    unsafe fn countClasses(&self) -> i32 {
        1
    }
    unsafe fn getClassInfo(&self, index: i32, info: *mut PClassInfo) -> tresult {
        if index != 0 || info.is_null() {
            return kInvalidArgument;
        }
        *info = std::mem::zeroed();
        (*info).cid = CID;
        (*info).cardinality = PClassInfo_::ClassCardinality_::kManyInstances as i32;
        text8("Audio Module Class", &mut (*info).category);
        text8("MiniMeters Craft Tap", &mut (*info).name);
        kResultOk
    }
    unsafe fn createInstance(
        &self,
        cid: FIDString,
        iid: FIDString,
        obj: *mut *mut c_void,
    ) -> tresult {
        if obj.is_null() {
            return kInvalidArgument;
        }
        *obj = ptr::null_mut();
        if cid.is_null() || iid.is_null() || ptr::read_unaligned(cid.cast::<TUID>()) != CID {
            return kInvalidArgument;
        }
        let instance = ComWrapper::new(Processor::default())
            .to_com_ptr::<FUnknown>()
            .unwrap();
        let p = instance.as_ptr();
        ((*(*p).vtbl).queryInterface)(p, iid as *mut TUID, obj)
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn GetPluginFactory() -> *mut IPluginFactory {
    ComWrapper::new(Factory)
        .to_com_ptr::<IPluginFactory>()
        .unwrap()
        .into_raw()
}
#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "system" fn InitDll() -> bool {
    true
}
#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "system" fn ExitDll() -> bool {
    true
}
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "system" fn ModuleEntry(_: *mut c_void) -> bool {
    true
}
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "system" fn ModuleExit() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn passthrough_in_place_and_double_precision_and_silence() {
        unsafe {
            let mut l = [0.25_f64, -0.75, 0.123456789123];
            let mut r = [0.5_f64, -0.125, 0.0];
            let expected = l;
            let mut channels = [l.as_mut_ptr(), r.as_mut_ptr()];
            assert_eq!(
                passthrough(channels.as_mut_ptr(), channels.as_mut_ptr(), 2, 3, 0, None),
                kResultOk
            );
            assert_eq!(l, expected);
            assert_eq!(
                passthrough(channels.as_mut_ptr(), channels.as_mut_ptr(), 2, 3, 2, None),
                kResultOk
            );
            assert_eq!(r, [0.0; 3]);
            assert_eq!(l, expected);
        }
    }
    #[test]
    fn factory_can_create_audio_processor() {
        unsafe {
            use vst3::Interface;
            let mut obj = ptr::null_mut();
            assert_eq!(
                Factory.createInstance(
                    CID.as_ptr().cast(),
                    IAudioProcessor::IID.as_ptr().cast(),
                    &mut obj
                ),
                kResultOk
            );
            let p = vst3::ComPtr::<IAudioProcessor>::from_raw(obj.cast()).unwrap();
            assert_eq!(p.getLatencySamples(), 0);
        }
    }
}
