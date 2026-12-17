//! Game controller support with PS5 DualSense, Xbox, and Generic profiles.
//! On macOS, uses Apple GameController.framework (`GCController`) for PS5/Xbox/MFi/Switch
//! controllers and falls back to IOKit (`IOHIDManager`) for raw USB/Bluetooth HID gamepads.

use crate::game::GameInputs;

pub const STICK_DEADZONE: f32 = 0.30;

/// User-selectable controller profile mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControllerProfile {
    Auto,
    Ps5,
    Xbox,
    Generic,
}

impl ControllerProfile {
    pub fn next(self) -> Self {
        match self {
            Self::Auto => Self::Ps5,
            Self::Ps5 => Self::Xbox,
            Self::Xbox => Self::Generic,
            Self::Generic => Self::Auto,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Ps5 => "PS5 DualSense",
            Self::Xbox => "Xbox",
            Self::Generic => "Generic",
        }
    }
}

/// Concrete hardware profile resolved for a controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectedKind {
    Ps5,
    Xbox,
    Generic,
}

impl DetectedKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ps5 => "PS5 DualSense",
            Self::Xbox => "Xbox",
            Self::Generic => "Generic",
        }
    }

    pub fn controls_summary(self) -> &'static str {
        match self {
            Self::Ps5 => "[Stick/D-Pad] Hop  [X/O] Confirm  [Create/L1] Coin  [Opt] 1P  [R1/Pad] 2P",
            Self::Xbox => "[Stick/D-Pad] Hop  [A/B] Confirm  [View/LB] Coin  [Menu] 1P  [RB/Share] 2P",
            Self::Generic => "[Stick/D-Pad] Hop  [S/E] Confirm  [Sel/L1] Coin  [Start] 1P  [R1] 2P",
        }
    }
}

/// Infers whether a connected gamepad is PS5/PlayStation, Xbox, or Generic.
pub fn detect_controller_kind(
    name: &str,
    category: &str,
    vendor_id: Option<u32>,
) -> DetectedKind {
    let combined = format!("{name} {category}").to_ascii_lowercase();
    if combined.contains("dualsense")
        || combined.contains("dualshock")
        || combined.contains("playstation")
        || combined.contains("ps5")
        || combined.contains("ps4")
        || vendor_id == Some(0x054C)
    {
        DetectedKind::Ps5
    } else if combined.contains("xbox")
        || combined.contains("xinput")
        || combined.contains("microsoft")
        || vendor_id == Some(0x045E)
    {
        DetectedKind::Xbox
    } else {
        DetectedKind::Generic
    }
}

/// Normalized snapshot of one physical game controller's state.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GamepadSnapshot {
    pub stick_x: f32,
    pub stick_y: f32,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub south: bool,
    pub east: bool,
    pub west: bool,
    pub north: bool,
    pub l1: bool,
    pub r1: bool,
    pub l2: bool,
    pub r2: bool,
    pub l3: bool,
    pub r3: bool,
    pub start: bool,
    pub select: bool,
    pub home: bool,
    pub touchpad: bool,
    pub share: bool,
}

/// Connected controller descriptor plus live input snapshot.
#[derive(Clone, Debug)]
pub struct ControllerInfo {
    pub name: String,
    pub category: String,
    pub backend: &'static str,
    pub vendor_id: Option<u32>,
    pub detected_kind: DetectedKind,
    pub state: GamepadSnapshot,
}

impl ControllerInfo {
    pub fn effective_kind(&self, selected: ControllerProfile) -> DetectedKind {
        match selected {
            ControllerProfile::Auto => self.detected_kind,
            ControllerProfile::Ps5 => DetectedKind::Ps5,
            ControllerProfile::Xbox => DetectedKind::Xbox,
            ControllerProfile::Generic => DetectedKind::Generic,
        }
    }
}

/// Mapped Frogger arcade + UI actions produced by a controller snapshot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControllerMappedInput {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub action: bool,
    pub coin: bool,
    pub start1: bool,
    pub start2: bool,
    pub toggle_panel: bool,
    pub toggle_scanlines: bool,
    pub cycle_profile: bool,
}

/// Maps a normalized `GamepadSnapshot` under a resolved `DetectedKind` profile.
pub fn map_snapshot_with_kind(
    s: &GamepadSnapshot,
    kind: DetectedKind,
) -> ControllerMappedInput {
    let up = s.dpad_up || s.stick_y > STICK_DEADZONE;
    let down = s.dpad_down || s.stick_y < -STICK_DEADZONE;
    let left = s.dpad_left || s.stick_x < -STICK_DEADZONE;
    let right = s.dpad_right || s.stick_x > STICK_DEADZONE;
    let action = s.south || s.west || s.east || s.r2;

    match kind {
        DetectedKind::Ps5 => ControllerMappedInput {
            up,
            down,
            left,
            right,
            action,
            coin: s.select || s.l1,
            start1: s.start,
            start2: s.r1 || s.touchpad,
            toggle_panel: s.l3 || s.home,
            toggle_scanlines: s.l2,
            cycle_profile: s.r3,
        },
        DetectedKind::Xbox => ControllerMappedInput {
            up,
            down,
            left,
            right,
            action,
            coin: s.select || s.l1,
            start1: s.start,
            start2: s.r1 || s.share,
            toggle_panel: s.l3 || s.home,
            toggle_scanlines: s.l2,
            cycle_profile: s.r3,
        },
        DetectedKind::Generic => ControllerMappedInput {
            up,
            down,
            left,
            right,
            action,
            coin: s.select || s.l1,
            start1: s.start,
            start2: s.r1,
            toggle_panel: s.l3 || s.home,
            toggle_scanlines: s.l2,
            cycle_profile: s.r3,
        },
    }
}

/// Edge-triggered UI commands extracted from controller state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ControllerUiEvents {
    pub toggle_panel: bool,
    pub toggle_scanlines: bool,
    pub cycle_profile: bool,
}

/// Aggregates connected controllers, resolves profiles, and merges into `GameInputs`.
pub struct ControllerManager {
    pub selected_profile: ControllerProfile,
    pub controllers: Vec<ControllerInfo>,
    prev_panel: bool,
    prev_scanlines: bool,
    prev_cycle_profile: bool,
    #[cfg(target_os = "macos")]
    backend: macos::MacControllerBackend,
}

impl ControllerManager {
    pub fn new() -> Self {
        Self {
            selected_profile: ControllerProfile::Auto,
            controllers: Vec::new(),
            prev_panel: false,
            prev_scanlines: false,
            prev_cycle_profile: false,
            #[cfg(target_os = "macos")]
            backend: macos::MacControllerBackend::new(),
        }
    }

    /// Polls OS controllers and returns merged `(GameInputs, ControllerUiEvents)`.
    pub fn poll(&mut self) -> (GameInputs, ControllerUiEvents) {
        #[cfg(target_os = "macos")]
        {
            self.controllers = self.backend.poll();
        }
        self.evaluate_controllers()
    }

    pub fn evaluate_controllers(&mut self) -> (GameInputs, ControllerUiEvents) {
        let mut inputs = GameInputs::default();
        let mut raw_panel = false;
        let mut raw_scanlines = false;
        let mut raw_cycle = false;

        if let Some(p1) = self.controllers.first() {
            let kind = p1.effective_kind(self.selected_profile);
            let m = map_snapshot_with_kind(&p1.state, kind);
            inputs.up |= m.up;
            inputs.down |= m.down;
            inputs.left |= m.left;
            inputs.right |= m.right;
            inputs.action |= m.action;
            inputs.coin1 |= m.coin;
            inputs.start1 |= m.start1;
            inputs.start2 |= m.start2;
            raw_panel |= m.toggle_panel;
            raw_scanlines |= m.toggle_scanlines;
            raw_cycle |= m.cycle_profile;
        }

        if let Some(p2) = self.controllers.get(1) {
            let kind = p2.effective_kind(self.selected_profile);
            let m = map_snapshot_with_kind(&p2.state, kind);
            inputs.p2_up |= m.up;
            inputs.p2_down |= m.down;
            inputs.p2_left |= m.left;
            inputs.p2_right |= m.right;
            inputs.p2_action |= m.action;
            inputs.coin2 |= m.coin;
            inputs.start2 |= m.start1 || m.start2;
        }

        let ui = ControllerUiEvents {
            toggle_panel: raw_panel && !self.prev_panel,
            toggle_scanlines: raw_scanlines && !self.prev_scanlines,
            cycle_profile: raw_cycle && !self.prev_cycle_profile,
        };
        self.prev_panel = raw_panel;
        self.prev_scanlines = raw_scanlines;
        self.prev_cycle_profile = raw_cycle;

        (inputs, ui)
    }

    pub fn active_profile_label(&self) -> &'static str {
        if let Some(c) = self.controllers.first() {
            c.effective_kind(self.selected_profile).label()
        } else {
            self.selected_profile.label()
        }
    }

    pub fn active_controls_summary(&self) -> &'static str {
        if let Some(c) = self.controllers.first() {
            c.effective_kind(self.selected_profile).controls_summary()
        } else {
            DetectedKind::Generic.controls_summary()
        }
    }
}

impl Default for ControllerManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::{detect_controller_kind, ControllerInfo, GamepadSnapshot};
    use objc::runtime::{Class, Object, BOOL, NO, YES};
    use objc::{msg_send, sel, sel_impl};
    use std::ffi::{c_void, CStr};
    use std::os::raw::c_char;
    use std::ptr;

    type CFTypeRef = *const c_void;
    type CFAllocatorRef = *const c_void;
    type CFStringRef = *const c_void;
    type CFDictionaryRef = *const c_void;
    type CFArrayRef = *const c_void;
    type CFSetRef = *const c_void;
    type CFNumberRef = *const c_void;
    type CFRunLoopRef = *const c_void;
    type IOHIDManagerRef = *mut c_void;
    type IOHIDDeviceRef = *mut c_void;
    type IOHIDElementRef = *mut c_void;
    type IOHIDValueRef = *mut c_void;

    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: isize = 3;
    const K_IO_HID_OPTIONS_NONE: u32 = 0;

    #[link(name = "GameController", kind = "framework")]
    extern "C" {}

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFRunLoopDefaultMode: CFStringRef;
        static kCFTypeDictionaryKeyCallBacks: u8;
        static kCFTypeDictionaryValueCallBacks: u8;
        static kCFTypeArrayCallBacks: u8;

        fn CFRelease(cf: CFTypeRef);
        fn CFGetTypeID(cf: CFTypeRef) -> usize;
        fn CFStringGetTypeID() -> usize;
        fn CFNumberGetTypeID() -> usize;
        fn CFRunLoopGetCurrent() -> CFRunLoopRef;
        fn CFStringCreateWithBytes(
            alloc: CFAllocatorRef,
            bytes: *const u8,
            num_bytes: isize,
            encoding: u32,
            is_external: u8,
        ) -> CFStringRef;
        fn CFStringGetCString(
            the_string: CFStringRef,
            buffer: *mut c_char,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFNumberCreate(
            alloc: CFAllocatorRef,
            the_type: isize,
            value_ptr: *const c_void,
        ) -> CFNumberRef;
        fn CFNumberGetValue(
            number: CFNumberRef,
            the_type: isize,
            value_ptr: *mut c_void,
        ) -> u8;
        fn CFDictionaryCreate(
            allocator: CFAllocatorRef,
            keys: *const *const c_void,
            values: *const *const c_void,
            num_values: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> CFDictionaryRef;
        fn CFArrayCreate(
            allocator: CFAllocatorRef,
            values: *const *const c_void,
            num_values: isize,
            callbacks: *const c_void,
        ) -> CFArrayRef;
        fn CFArrayGetCount(the_array: CFArrayRef) -> isize;
        fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: isize) -> *const c_void;
        fn CFSetGetCount(the_set: CFSetRef) -> isize;
        fn CFSetGetValues(the_set: CFSetRef, values: *mut *const c_void);
    }

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOHIDManagerCreate(allocator: CFAllocatorRef, options: u32) -> IOHIDManagerRef;
        fn IOHIDManagerOpen(manager: IOHIDManagerRef, options: u32) -> i32;
        fn IOHIDManagerClose(manager: IOHIDManagerRef, options: u32) -> i32;
        fn IOHIDManagerSetDeviceMatchingMultiple(manager: IOHIDManagerRef, multiple: CFArrayRef);
        fn IOHIDManagerScheduleWithRunLoop(
            manager: IOHIDManagerRef,
            run_loop: CFRunLoopRef,
            run_loop_mode: CFStringRef,
        );
        fn IOHIDManagerCopyDevices(manager: IOHIDManagerRef) -> CFSetRef;
        fn IOHIDDeviceGetProperty(device: IOHIDDeviceRef, key: CFStringRef) -> CFTypeRef;
        fn IOHIDDeviceCopyMatchingElements(
            device: IOHIDDeviceRef,
            matching: CFDictionaryRef,
            options: u32,
        ) -> CFArrayRef;
        fn IOHIDDeviceGetValue(
            device: IOHIDDeviceRef,
            element: IOHIDElementRef,
            value: *mut IOHIDValueRef,
        ) -> i32;
        fn IOHIDElementGetType(element: IOHIDElementRef) -> u32;
        fn IOHIDElementGetUsagePage(element: IOHIDElementRef) -> u32;
        fn IOHIDElementGetUsage(element: IOHIDElementRef) -> u32;
        fn IOHIDElementGetLogicalMin(element: IOHIDElementRef) -> isize;
        fn IOHIDElementGetLogicalMax(element: IOHIDElementRef) -> isize;
        fn IOHIDValueGetIntegerValue(value: IOHIDValueRef) -> isize;
    }

    pub struct MacControllerBackend {
        hid_manager: IOHIDManagerRef,
        key_vendor_id: CFStringRef,
        key_product: CFStringRef,
    }

    impl MacControllerBackend {
        pub fn new() -> Self {
            unsafe {
                if let Some(gc_cls) = Class::get("GCController") {
                    let responds_bg: BOOL = msg_send![
                        gc_cls,
                        respondsToSelector: sel!(setShouldMonitorBackgroundEvents:)
                    ];
                    if responds_bg != NO {
                        let _: () = msg_send![gc_cls, setShouldMonitorBackgroundEvents: YES];
                    }
                    let responds_disc: BOOL = msg_send![
                        gc_cls,
                        respondsToSelector: sel!(startWirelessControllerDiscoveryWithCompletionHandler:)
                    ];
                    if responds_disc != NO {
                        let nil_handler: *mut Object = ptr::null_mut();
                        let _: () = msg_send![
                            gc_cls,
                            startWirelessControllerDiscoveryWithCompletionHandler: nil_handler
                        ];
                    }
                }

                Self {
                    hid_manager: create_hid_gamepad_manager(),
                    key_vendor_id: cf_str("VendorID"),
                    key_product: cf_str("Product"),
                }
            }
        }

        pub fn poll(&self) -> Vec<ControllerInfo> {
            let mut out = Vec::new();
            unsafe {
                poll_gc_controllers(&mut out);
                if !self.hid_manager.is_null() {
                    poll_raw_hid_controllers(
                        self.hid_manager,
                        self.key_vendor_id,
                        self.key_product,
                        &mut out,
                    );
                }
            }
            out
        }
    }

    impl Drop for MacControllerBackend {
        fn drop(&mut self) {
            unsafe {
                if !self.hid_manager.is_null() {
                    IOHIDManagerClose(self.hid_manager, K_IO_HID_OPTIONS_NONE);
                    CFRelease(self.hid_manager);
                }
                if !self.key_vendor_id.is_null() {
                    CFRelease(self.key_vendor_id);
                }
                if !self.key_product.is_null() {
                    CFRelease(self.key_product);
                }
            }
        }
    }

    unsafe fn cf_str(s: &str) -> CFStringRef {
        CFStringCreateWithBytes(
            ptr::null(),
            s.as_ptr(),
            s.len() as isize,
            K_CF_STRING_ENCODING_UTF8,
            0,
        )
    }

    unsafe fn nsstring_to_string(ns: *mut Object) -> String {
        if ns.is_null() {
            return String::new();
        }
        let ptr: *const c_char = msg_send![ns, UTF8String];
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }

    unsafe fn btn_pressed(btn: *mut Object) -> bool {
        if btn.is_null() {
            return false;
        }
        let p: BOOL = msg_send![btn, isPressed];
        p != NO
    }

    unsafe fn btn_value(btn: *mut Object) -> f32 {
        if btn.is_null() {
            return 0.0;
        }
        let v: f32 = msg_send![btn, value];
        v
    }

    unsafe fn axis_value(axis: *mut Object) -> f32 {
        if axis.is_null() {
            return 0.0;
        }
        let v: f32 = msg_send![axis, value];
        v
    }

    unsafe fn poll_gc_controllers(out: &mut Vec<ControllerInfo>) {
        let Some(gc_cls) = Class::get("GCController") else {
            return;
        };
        let arr: *mut Object = msg_send![gc_cls, controllers];
        if arr.is_null() {
            return;
        }
        let count: usize = msg_send![arr, count];
        let ds_cls = Class::get("GCDualSenseGamepad");
        let xb_cls = Class::get("GCXboxGamepad");

        for i in 0..count {
            let ctrl: *mut Object = msg_send![arr, objectAtIndex: i];
            if ctrl.is_null() {
                continue;
            }
            let vendor_ns: *mut Object = msg_send![ctrl, vendorName];
            let cat_ns: *mut Object = msg_send![ctrl, productCategory];
            let mut name = nsstring_to_string(vendor_ns);
            let category = nsstring_to_string(cat_ns);
            if name.is_empty() {
                name = if category.is_empty() {
                    "Game Controller".to_string()
                } else {
                    category.clone()
                };
            }

            let ext: *mut Object = msg_send![ctrl, extendedGamepad];
            let mut snap = GamepadSnapshot::default();
            if !ext.is_null() {
                let dpad: *mut Object = msg_send![ext, dpad];
                if !dpad.is_null() {
                    let left: *mut Object = msg_send![dpad, left];
                    let right: *mut Object = msg_send![dpad, right];
                    let up: *mut Object = msg_send![dpad, up];
                    let down: *mut Object = msg_send![dpad, down];
                    snap.dpad_left = btn_pressed(left);
                    snap.dpad_right = btn_pressed(right);
                    snap.dpad_up = btn_pressed(up);
                    snap.dpad_down = btn_pressed(down);
                }

                let lstick: *mut Object = msg_send![ext, leftThumbstick];
                if !lstick.is_null() {
                    let xaxis: *mut Object = msg_send![lstick, xAxis];
                    let yaxis: *mut Object = msg_send![lstick, yAxis];
                    snap.stick_x = axis_value(xaxis);
                    snap.stick_y = axis_value(yaxis);
                }

                let btn_a: *mut Object = msg_send![ext, buttonA];
                let btn_b: *mut Object = msg_send![ext, buttonB];
                let btn_x: *mut Object = msg_send![ext, buttonX];
                let btn_y: *mut Object = msg_send![ext, buttonY];
                let l1: *mut Object = msg_send![ext, leftShoulder];
                let r1: *mut Object = msg_send![ext, rightShoulder];
                let l2: *mut Object = msg_send![ext, leftTrigger];
                let r2: *mut Object = msg_send![ext, rightTrigger];
                let menu: *mut Object = msg_send![ext, buttonMenu];

                snap.south = btn_pressed(btn_a);
                snap.east = btn_pressed(btn_b);
                snap.west = btn_pressed(btn_x);
                snap.north = btn_pressed(btn_y);
                snap.l1 = btn_pressed(l1);
                snap.r1 = btn_pressed(r1);
                snap.l2 = btn_pressed(l2) || btn_value(l2) > 0.35;
                snap.r2 = btn_pressed(r2) || btn_value(r2) > 0.35;
                snap.start = btn_pressed(menu);

                let has_opt: BOOL = msg_send![ext, respondsToSelector: sel!(buttonOptions)];
                if has_opt != NO {
                    let opt: *mut Object = msg_send![ext, buttonOptions];
                    snap.select = btn_pressed(opt);
                }
                let has_home: BOOL = msg_send![ext, respondsToSelector: sel!(buttonHome)];
                if has_home != NO {
                    let home: *mut Object = msg_send![ext, buttonHome];
                    snap.home = btn_pressed(home);
                }
                let has_l3: BOOL = msg_send![ext, respondsToSelector: sel!(leftThumbstickButton)];
                if has_l3 != NO {
                    let l3: *mut Object = msg_send![ext, leftThumbstickButton];
                    snap.l3 = btn_pressed(l3);
                }
                let has_r3: BOOL = msg_send![ext, respondsToSelector: sel!(rightThumbstickButton)];
                if has_r3 != NO {
                    let r3: *mut Object = msg_send![ext, rightThumbstickButton];
                    snap.r3 = btn_pressed(r3);
                }

                if let Some(ds) = ds_cls {
                    let is_ds: BOOL = msg_send![ext, isKindOfClass: ds];
                    if is_ds != NO {
                        let has_tp: BOOL = msg_send![ext, respondsToSelector: sel!(touchpadButton)];
                        if has_tp != NO {
                            let tp: *mut Object = msg_send![ext, touchpadButton];
                            snap.touchpad = btn_pressed(tp);
                        }
                    }
                }
                if let Some(xb) = xb_cls {
                    let is_xb: BOOL = msg_send![ext, isKindOfClass: xb];
                    if is_xb != NO {
                        let has_sh: BOOL = msg_send![ext, respondsToSelector: sel!(buttonShare)];
                        if has_sh != NO {
                            let sh: *mut Object = msg_send![ext, buttonShare];
                            snap.share = btn_pressed(sh);
                        }
                    }
                }
            } else {
                let micro: *mut Object = msg_send![ctrl, microGamepad];
                if micro.is_null() {
                    continue;
                }
                let dpad: *mut Object = msg_send![micro, dpad];
                if !dpad.is_null() {
                    let left: *mut Object = msg_send![dpad, left];
                    let right: *mut Object = msg_send![dpad, right];
                    let up: *mut Object = msg_send![dpad, up];
                    let down: *mut Object = msg_send![dpad, down];
                    snap.dpad_left = btn_pressed(left);
                    snap.dpad_right = btn_pressed(right);
                    snap.dpad_up = btn_pressed(up);
                    snap.dpad_down = btn_pressed(down);
                }
                let btn_a: *mut Object = msg_send![micro, buttonA];
                let btn_x: *mut Object = msg_send![micro, buttonX];
                let menu: *mut Object = msg_send![micro, buttonMenu];
                snap.south = btn_pressed(btn_a);
                snap.west = btn_pressed(btn_x);
                snap.start = btn_pressed(menu);
            }

            let detected_kind = detect_controller_kind(&name, &category, None);
            out.push(ControllerInfo {
                name,
                category,
                backend: "GameController",
                vendor_id: None,
                detected_kind,
                state: snap,
            });
        }
    }

    unsafe fn create_hid_gamepad_manager() -> IOHIDManagerRef {
        let mgr = IOHIDManagerCreate(ptr::null(), K_IO_HID_OPTIONS_NONE);
        if mgr.is_null() {
            return ptr::null_mut();
        }

        let k_usage_page = cf_str("DeviceUsagePage");
        let k_usage = cf_str("DeviceUsage");
        let page_num_val: i32 = 0x01;
        let page_num = CFNumberCreate(
            ptr::null(),
            K_CF_NUMBER_SINT32_TYPE,
            (&raw const page_num_val).cast(),
        );

        let usages: [i32; 3] = [0x04, 0x05, 0x08];
        let mut dicts = [ptr::null::<c_void>(); 3];
        for (idx, &u) in usages.iter().enumerate() {
            let u_num = CFNumberCreate(
                ptr::null(),
                K_CF_NUMBER_SINT32_TYPE,
                (&raw const u).cast(),
            );
            let keys = [k_usage_page, k_usage];
            let vals = [page_num, u_num];
            dicts[idx] = CFDictionaryCreate(
                ptr::null(),
                keys.as_ptr(),
                vals.as_ptr(),
                2,
                (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
                (&raw const kCFTypeDictionaryValueCallBacks).cast(),
            );
            CFRelease(u_num);
        }

        let matching_arr = CFArrayCreate(
            ptr::null(),
            dicts.as_ptr(),
            dicts.len() as isize,
            (&raw const kCFTypeArrayCallBacks).cast(),
        );
        IOHIDManagerSetDeviceMatchingMultiple(mgr, matching_arr);

        for d in dicts {
            CFRelease(d);
        }
        CFRelease(matching_arr);
        CFRelease(page_num);
        CFRelease(k_usage_page);
        CFRelease(k_usage);

        IOHIDManagerScheduleWithRunLoop(mgr, CFRunLoopGetCurrent(), kCFRunLoopDefaultMode);
        let rc = IOHIDManagerOpen(mgr, K_IO_HID_OPTIONS_NONE);
        if rc != 0 {
            CFRelease(mgr);
            return ptr::null_mut();
        }
        mgr
    }

    unsafe fn hid_prop_string(dev: IOHIDDeviceRef, key: CFStringRef) -> Option<String> {
        let val = IOHIDDeviceGetProperty(dev, key);
        if val.is_null() || CFGetTypeID(val) != CFStringGetTypeID() {
            return None;
        }
        let mut buf = [0 as c_char; 256];
        if CFStringGetCString(val, buf.as_mut_ptr(), buf.len() as isize, K_CF_STRING_ENCODING_UTF8) != 0 {
            Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
        } else {
            None
        }
    }

    unsafe fn hid_prop_i32(dev: IOHIDDeviceRef, key: CFStringRef) -> Option<i32> {
        let val = IOHIDDeviceGetProperty(dev, key);
        if val.is_null() || CFGetTypeID(val) != CFNumberGetTypeID() {
            return None;
        }
        let mut num = 0i32;
        if CFNumberGetValue(val, K_CF_NUMBER_SINT32_TYPE, (&raw mut num).cast()) != 0 {
            Some(num)
        } else {
            None
        }
    }

    unsafe fn poll_raw_hid_controllers(
        mgr: IOHIDManagerRef,
        key_vendor_id: CFStringRef,
        key_product: CFStringRef,
        out: &mut Vec<ControllerInfo>,
    ) {
        let set = IOHIDManagerCopyDevices(mgr);
        if set.is_null() {
            return;
        }
        let gc_cls = Class::get("GCController");
        let supports_hid = gc_cls
            .map(|c| {
                let r: BOOL = msg_send![c, respondsToSelector: sel!(supportsHIDDevice:)];
                r != NO
            })
            .unwrap_or(false);

        let count = CFSetGetCount(set);
        if count > 0 {
            let mut devs = vec![ptr::null::<c_void>(); count as usize];
            CFSetGetValues(set, devs.as_mut_ptr());
            for dev_ptr in devs {
                let dev = dev_ptr as IOHIDDeviceRef;
                if dev.is_null() {
                    continue;
                }
                if supports_hid {
                    if let Some(c) = gc_cls {
                        let managed: BOOL = msg_send![c, supportsHIDDevice: dev];
                        if managed != NO {
                            continue;
                        }
                    }
                }

                let elems = IOHIDDeviceCopyMatchingElements(dev, ptr::null(), 0);
                if elems.is_null() {
                    continue;
                }
                let elem_count = CFArrayGetCount(elems);
                let mut buttons = [false; 20];
                let mut max_btn_usage = 0u32;
                let mut snap = GamepadSnapshot::default();

                for idx in 0..elem_count {
                    let elem = CFArrayGetValueAtIndex(elems, idx) as IOHIDElementRef;
                    if elem.is_null() {
                        continue;
                    }
                    let etype = IOHIDElementGetType(elem);
                    if !(1..=3).contains(&etype) {
                        continue;
                    }
                    let mut val_ref: IOHIDValueRef = ptr::null_mut();
                    if IOHIDDeviceGetValue(dev, elem, &mut val_ref) != 0 || val_ref.is_null() {
                        continue;
                    }
                    let page = IOHIDElementGetUsagePage(elem);
                    let usage = IOHIDElementGetUsage(elem);
                    let raw = IOHIDValueGetIntegerValue(val_ref);

                    if page == 0x09 && (1..=20).contains(&usage) {
                        max_btn_usage = max_btn_usage.max(usage);
                        buttons[(usage - 1) as usize] = raw != 0;
                    } else if page == 0x01 {
                        let lmin = IOHIDElementGetLogicalMin(elem);
                        let lmax = IOHIDElementGetLogicalMax(elem);
                        match usage {
                            0x30 => {
                                if lmax > lmin {
                                    let norm = ((raw - lmin) as f32 / (lmax - lmin) as f32) * 2.0 - 1.0;
                                    snap.stick_x = norm.clamp(-1.0, 1.0);
                                }
                            }
                            0x31 => {
                                if lmax > lmin {
                                    let norm = ((raw - lmin) as f32 / (lmax - lmin) as f32) * 2.0 - 1.0;
                                    snap.stick_y = (-norm).clamp(-1.0, 1.0);
                                }
                            }
                            0x39 => {
                                let hat = raw - lmin;
                                if (0..=7).contains(&hat) {
                                    snap.dpad_up = matches!(hat, 0 | 1 | 7);
                                    snap.dpad_right = matches!(hat, 1 | 2 | 3);
                                    snap.dpad_down = matches!(hat, 3 | 4 | 5);
                                    snap.dpad_left = matches!(hat, 5 | 6 | 7);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                CFRelease(elems);

                snap.south = buttons[0];
                snap.east = buttons[1];
                snap.west = buttons[2];
                snap.north = buttons[3];
                snap.l1 = buttons[4];
                snap.r1 = buttons[5];
                if max_btn_usage <= 8 {
                    snap.select = buttons[6];
                    snap.start = buttons[7];
                } else {
                    snap.l2 = buttons[6];
                    snap.r2 = buttons[7];
                    snap.select = buttons[8];
                    snap.start = buttons[9];
                    snap.l3 = buttons[10];
                    snap.r3 = buttons[11];
                    snap.home = buttons[12];
                    snap.touchpad = buttons[13];
                }

                let name = hid_prop_string(dev, key_product)
                    .unwrap_or_else(|| "Generic USB HID Gamepad".to_string());
                let vendor_id = hid_prop_i32(dev, key_vendor_id).map(|v| v as u32);
                let detected_kind = detect_controller_kind(&name, "HID Gamepad", vendor_id);
                out.push(ControllerInfo {
                    name,
                    category: "USB/BT HID".to_string(),
                    backend: "IOHID",
                    vendor_id,
                    detected_kind,
                    state: snap,
                });
            }
        }
        CFRelease(set);
    }
}
