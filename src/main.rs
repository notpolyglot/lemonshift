#![allow(deprecated)] // activateIgnoringOtherApps is the simplest cross-version call

mod config;
mod gamma;
mod login;

use std::cell::{Cell, OnceCell, RefCell};
use std::ffi::c_void;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{define_class, msg_send, sel, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
    NSButton, NSControlStateValueOff, NSControlStateValueOn, NSDatePicker,
    NSDatePickerElementFlags, NSDatePickerStyle, NSFont, NSImage, NSMenu, NSMenuItem, NSRunningApplication, NSSlider,
    NSStatusBar, NSStatusItem, NSTextField, NSVariableStatusItemLength, NSWindow,
    NSWindowDelegate, NSWindowStyleMask, NSWorkspace, NSWorkspaceDidWakeNotification,
};
use objc2_foundation::{
    NSBundle, NSCalendar, NSCalendarUnit, NSDate, NSDateFormatter, NSDateFormatterStyle,
    NSDistributedNotificationCenter, NSNotification, NSPoint, NSRect,
    NSSize, NSString, NSTimer,
};

use config::{Config, Mode};
use gamma::Gamma;

const OPEN_SETTINGS_NOTIFICATION: &str = "app.lemon.LemonShift.openSettings";
/// Bundle ID of this app's previous name (BlueLight).
const LEGACY_BUNDLE_ID: &str = "com.bluelight.filter";

fn ns(s: &str) -> Retained<NSString> {
    NSString::from_str(s)
}

/// Local time in minutes after midnight (with fractional seconds).
fn now_minutes() -> f64 {
    let cal = NSCalendar::currentCalendar();
    let now = NSDate::now();
    let h = cal.component_fromDate(NSCalendarUnit::Hour, &now) as f64;
    let m = cal.component_fromDate(NSCalendarUnit::Minute, &now) as f64;
    let s = cal.component_fromDate(NSCalendarUnit::Second, &now) as f64;
    h * 60.0 + m + s / 60.0
}

/// Today's date at `min` minutes after midnight.
fn date_for_minutes(min: u32) -> Retained<NSDate> {
    let start = NSCalendar::currentCalendar().startOfDayForDate(&NSDate::now());
    start.dateByAddingTimeInterval(min as f64 * 60.0)
}

fn minutes_of(date: &NSDate) -> u32 {
    let cal = NSCalendar::currentCalendar();
    let h = cal.component_fromDate(NSCalendarUnit::Hour, date) as u32;
    let m = cal.component_fromDate(NSCalendarUnit::Minute, date) as u32;
    h * 60 + m
}

/// Formats minutes-after-midnight using the user's 12/24h preference.
fn format_time(min: u32) -> String {
    NSDateFormatter::localizedStringFromDate_dateStyle_timeStyle(
        &date_for_minutes(min),
        NSDateFormatterStyle::NoStyle,
        NSDateFormatterStyle::ShortStyle,
    )
    .to_string()
}

fn strength_text(strength: f64) -> String {
    format!("{:.0}% · {:.0}K", strength, gamma::kelvin(strength))
}


fn warmup_text(min: u32) -> String {
    match min {
        0 => "Instant — no warm-up".to_string(),
        m if m % 60 == 0 => format!("{} h", m / 60),
        m if m > 60 => format!("{} h {} min", m / 60, m % 60),
        m => format!("{m} min"),
    }
}

struct Settings {
    window: Retained<NSWindow>,
    on_picker: Retained<NSDatePicker>,
    off_picker: Retained<NSDatePicker>,
    start_slider: Retained<NSSlider>,
    start_label: Retained<NSTextField>,
    end_slider: Retained<NSSlider>,
    end_label: Retained<NSTextField>,
    warmup_slider: Retained<NSSlider>,
    warmup_label: Retained<NSTextField>,
    login_box: Retained<NSButton>,
}

struct Menu {
    status: Retained<NSStatusItem>,
    info: Retained<NSMenuItem>,
    modes: [Retained<NSMenuItem>; 3],
    login: Retained<NSMenuItem>,
}

struct Ivars {
    cfg: RefCell<Config>,
    first_run: bool,
    gamma: RefCell<Gamma>,
    menu: OnceCell<Menu>,
    settings: RefCell<Option<Settings>>,
    /// While dragging a slider, show this tint regardless of schedule.
    preview: Cell<Option<f64>>,
    /// Last icon state shown (true = filter active), to avoid redundant redraws.
    icon_active: Cell<Option<bool>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "LemonShiftDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _n: &NSNotification) {
            self.setup();
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _n: &NSNotification) {
            self.ivars().gamma.borrow_mut().restore();
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _n: &NSNotification) {
            // Free the settings window once it's closed (deferred so we don't
            // release it in the middle of its own close).
            self.ivars().preview.set(None);
            self.perform_after(sel!(dropSettings:), 0.0);
            self.perform_after(sel!(tick:), 0.0);
        }
    }

    impl Delegate {
        #[unsafe(method(tick:))]
        fn tick(&self, _sender: Option<&AnyObject>) {
            self.update();
        }

        #[unsafe(method(displaysChanged:))]
        fn displays_changed(&self, _sender: Option<&AnyObject>) {
            self.ivars().gamma.borrow_mut().restore();
            self.update();
        }

        #[unsafe(method(setMode:))]
        fn set_mode(&self, sender: &NSMenuItem) {
            let mode = match sender.tag() {
                1 => Mode::On,
                2 => Mode::Off,
                _ => Mode::Auto,
            };
            self.edit_config(|c| c.mode = mode);
        }

        #[unsafe(method(openSettings:))]
        fn open_settings_action(&self, _sender: Option<&AnyObject>) {
            self.open_settings();
        }

        #[unsafe(method(toggleLogin:))]
        fn toggle_login(&self, _sender: Option<&AnyObject>) {
            login::set(!login::is_enabled());
            self.update();
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&AnyObject>) {
            self.ivars().gamma.borrow_mut().restore();
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }

        #[unsafe(method(timeChanged:))]
        fn time_changed(&self, _sender: Option<&AnyObject>) {
            let times = self.ivars().settings.borrow().as_ref().map(|s| {
                (minutes_of(&s.on_picker.dateValue()), minutes_of(&s.off_picker.dateValue()))
            });
            if let Some((on, off)) = times {
                self.edit_config(|c| {
                    c.on_min = on;
                    c.off_min = off;
                });
            }
        }

        #[unsafe(method(endChanged:))]
        fn end_changed(&self, _sender: Option<&AnyObject>) {
            let Some(value) =
                self.ivars().settings.borrow().as_ref().map(|s| s.end_slider.doubleValue())
            else {
                return;
            };
            let end = value.round() as u32;
            self.edit_config(|c| c.end = end);
            self.preview(end as f64);
        }

        #[unsafe(method(startChanged:))]
        fn start_changed(&self, _sender: Option<&AnyObject>) {
            let Some(value) =
                self.ivars().settings.borrow().as_ref().map(|s| s.start_slider.doubleValue())
            else {
                return;
            };
            let start = value.round() as u32;
            self.edit_config(|c| c.start = start);
            self.preview(start as f64);
        }

        #[unsafe(method(warmupChanged:))]
        fn warmup_changed(&self, _sender: Option<&AnyObject>) {
            let Some(value) =
                self.ivars().settings.borrow().as_ref().map(|s| s.warmup_slider.doubleValue())
            else {
                return;
            };
            self.edit_config(|c| c.warmup_min = value.round() as u32);
        }

        #[unsafe(method(endPreview:))]
        fn end_preview(&self, _sender: Option<&AnyObject>) {
            self.ivars().preview.set(None);
            self.update();
        }

        #[unsafe(method(dropSettings:))]
        fn drop_settings(&self, _sender: Option<&AnyObject>) {
            self.ivars().settings.borrow_mut().take();
        }
    }
);

impl Delegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let (cfg, first_run) = Config::load();
        let this = Self::alloc(mtm).set_ivars(Ivars {
            cfg: RefCell::new(cfg),
            first_run,
            gamma: RefCell::new(Gamma::new()),
            menu: OnceCell::new(),
            settings: RefCell::new(None),
            preview: Cell::new(None),
            icon_active: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }

    fn target(&self) -> &AnyObject {
        self.as_ref()
    }

    fn perform_after(&self, sel: Sel, delay: f64) {
        let none: Option<&AnyObject> = None;
        unsafe {
            let _: () = msg_send![self, performSelector: sel, withObject: none, afterDelay: delay];
        }
    }

    fn cancel_perform(&self, sel: Sel) {
        let none: Option<&AnyObject> = None;
        unsafe {
            let _: () = msg_send![
                NSObject::class(),
                cancelPreviousPerformRequestsWithTarget: self.target(),
                selector: sel,
                object: none
            ];
        }
    }

    /// Show `tint` on screen while a slider is dragged, returning to the
    /// normal schedule shortly after the user stops.
    fn preview(&self, tint: f64) {
        self.ivars().preview.set(Some(tint));
        self.update();
        self.cancel_perform(sel!(endPreview:));
        self.perform_after(sel!(endPreview:), 1.5);
    }

    fn edit_config(&self, f: impl FnOnce(&mut Config)) {
        {
            let mut cfg = self.ivars().cfg.borrow_mut();
            f(&mut cfg);
            cfg.save();
        }
        self.update();
    }

    fn menu_item(&self, title: &str, action: Option<Sel>, key: &str) -> Retained<NSMenuItem> {
        let item = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(self.mtm()),
                &ns(title),
                action,
                &ns(key),
            )
        };
        unsafe { item.setTarget(Some(self.target())) };
        item
    }

    fn setup(&self) {
        let mtm = self.mtm();

        if self.ivars().first_run {
            login::set(true);
            self.ivars().cfg.borrow().save();
        } else if login::is_enabled() {
            login::set(true); // refresh the path in case the app was moved
        }

        // Menu bar item.
        let status = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        let menu = NSMenu::new(mtm);
        menu.setAutoenablesItems(false);

        let info = self.menu_item("", None, "");
        info.setEnabled(false);
        menu.addItem(&info);
        menu.addItem(&NSMenuItem::separatorItem(mtm));

        let modes = ["Auto (Schedule)", "Always On", "Off"].map(|t| self.menu_item(t, Some(sel!(setMode:)), ""));
        for (i, item) in modes.iter().enumerate() {
            item.setTag(i as isize);
            menu.addItem(item);
        }
        menu.addItem(&NSMenuItem::separatorItem(mtm));

        menu.addItem(&self.menu_item("Settings…", Some(sel!(openSettings:)), ","));
        let login_item = self.menu_item("Open at Login", Some(sel!(toggleLogin:)), "");
        menu.addItem(&login_item);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&self.menu_item("Quit LemonShift", Some(sel!(quit:)), "q"));

        status.setMenu(Some(&menu));
        let _ = self.ivars().menu.set(Menu { status, info, modes, login: login_item });

        // Re-evaluate the schedule (and re-assert the gamma table, which macOS
        // can reset on wake or display changes) every 15s.
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                15.0,
                self.target(),
                sel!(tick:),
                None,
                true,
            )
        };
        timer.setTolerance(5.0);

        // Display plugged in / resolution changed / wake from sleep.
        unsafe {
            gamma::CGDisplayRegisterReconfigurationCallback(
                display_changed,
                self as *const Self as *mut c_void,
            );
            NSWorkspace::sharedWorkspace().notificationCenter().addObserver_selector_name_object(
                self.target(),
                sel!(displaysChanged:),
                Some(NSWorkspaceDidWakeNotification),
                None,
            );
            // Launching the app again while it's running opens Settings.
            NSDistributedNotificationCenter::defaultCenter().addObserver_selector_name_object(
                self.target(),
                sel!(openSettings:),
                Some(&ns(OPEN_SETTINGS_NOTIFICATION)),
                None,
            );
        }

        self.update();
        if self.ivars().first_run {
            self.open_settings();
        }
    }

    /// Apply the filter for the current time and refresh all UI.
    fn update(&self) {
        let iv = self.ivars();
        let cfg = iv.cfg.borrow().clone();
        let strength = iv.preview.get().unwrap_or_else(|| cfg.tint(now_minutes()));
        iv.gamma.borrow_mut().apply(strength);
        let active = strength >= 0.5;
        let login_on = login::is_enabled();

        if let Some(m) = iv.menu.get() {
            let info = match (active, cfg.mode) {
                (true, _) => format!("Filter on — {}", strength_text(strength)),
                (false, Mode::Off) => "Filter off".to_string(),
                (false, _) => format!("Filter off — turns on at {}", format_time(cfg.on_min)),
            };
            m.info.setTitle(&ns(&info));
            let selected = match cfg.mode {
                Mode::Auto => 0,
                Mode::On => 1,
                Mode::Off => 2,
            };
            for (i, item) in m.modes.iter().enumerate() {
                item.setState(if i == selected { NSControlStateValueOn } else { NSControlStateValueOff });
            }
            m.login.setState(if login_on { NSControlStateValueOn } else { NSControlStateValueOff });

            if iv.icon_active.get() != Some(active) {
                iv.icon_active.set(Some(active));
                let symbol = if active { "moon.fill" } else { "sun.max" };
                if let (Some(button), Some(image)) = (
                    m.status.button(self.mtm()),
                    NSImage::imageWithSystemSymbolName_accessibilityDescription(&ns(symbol), Some(&ns("LemonShift"))),
                ) {
                    image.setTemplate(true);
                    button.setImage(Some(&image));
                }
            }
        }

        if let Some(s) = iv.settings.borrow().as_ref() {
            s.start_label.setStringValue(&ns(&strength_text(cfg.start as f64)));
            s.end_label.setStringValue(&ns(&strength_text(cfg.end as f64)));
            s.warmup_label.setStringValue(&ns(&warmup_text(cfg.warmup_min)));
            s.start_slider.setEnabled(cfg.warmup_min > 0);
            s.login_box.setState(if login_on { NSControlStateValueOn } else { NSControlStateValueOff });
        }
    }

    fn open_settings(&self) {
        let mtm = self.mtm();
        if self.ivars().settings.borrow().is_none() {
            let s = self.build_settings();
            *self.ivars().settings.borrow_mut() = Some(s);
            self.update();
        }
        if let Some(s) = self.ivars().settings.borrow().as_ref() {
            s.window.makeKeyAndOrderFront(None);
        }
        NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    }

    fn build_settings(&self) -> Settings {
        let mtm = self.mtm();
        let cfg = self.ivars().cfg.borrow().clone();
        let rect = |x: f64, y: f64, w: f64, h: f64| NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));

        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, 400.0, 370.0),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&ns("LemonShift Settings"));
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        let content = window.contentView().expect("window has a content view");

        let label = |text: &str, y: f64| {
            let l = NSTextField::labelWithString(&ns(text), mtm);
            l.setFrame(rect(24.0, y, 130.0, 20.0));
            content.addSubview(&l);
        };
        let picker = |min: u32, y: f64| {
            let p = NSDatePicker::new(mtm);
            p.setDatePickerStyle(NSDatePickerStyle::TextFieldAndStepper);
            p.setDatePickerElements(NSDatePickerElementFlags::HourMinute);
            p.setDateValue(&date_for_minutes(min));
            unsafe {
                p.setTarget(Some(self.target()));
                p.setAction(Some(sel!(timeChanged:)));
            }
            p.setFrame(rect(160.0, y - 2.0, 120.0, 24.0));
            content.addSubview(&p);
            p
        };

        // A labelled slider with a small caption underneath showing its value.
        let slider_row = |name: &str, value: f64, max: f64, action: Sel, caption: &str, y: f64| {
            label(name, y + 2.0);
            let slider = unsafe {
                NSSlider::sliderWithValue_minValue_maxValue_target_action(
                    value,
                    0.0,
                    max,
                    Some(self.target()),
                    Some(action),
                    mtm,
                )
            };
            slider.setContinuous(true);
            slider.setFrame(rect(158.0, y, 216.0, 24.0));
            content.addSubview(&slider);
            let caption = NSTextField::labelWithString(&ns(caption), mtm);
            caption.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
            caption.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
            caption.setFrame(rect(160.0, y - 22.0, 220.0, 18.0));
            content.addSubview(&caption);
            (slider, caption)
        };

        label("Turn on at", 320.0);
        let on_picker = picker(cfg.on_min, 320.0);
        label("Turn off at", 284.0);
        let off_picker = picker(cfg.off_min, 284.0);

        let (start_slider, start_label) = slider_row(
            "Start at",
            cfg.start as f64,
            100.0,
            sel!(startChanged:),
            &strength_text(cfg.start as f64),
            238.0,
        );
        let (end_slider, end_label) = slider_row(
            "End at",
            cfg.end as f64,
            100.0,
            sel!(endChanged:),
            &strength_text(cfg.end as f64),
            178.0,
        );
        let (warmup_slider, warmup_label) = slider_row(
            "Warm up over",
            cfg.warmup_min as f64,
            config::MAX_WARMUP_MIN as f64,
            sel!(warmupChanged:),
            &warmup_text(cfg.warmup_min),
            118.0,
        );
        // Snap warm-up to 15-minute steps.
        warmup_slider.setNumberOfTickMarks((config::MAX_WARMUP_MIN / 15 + 1) as isize);
        warmup_slider.setAllowsTickMarkValuesOnly(true);

        let login_box = unsafe {
            NSButton::checkboxWithTitle_target_action(
                &ns("Open at login"),
                Some(self.target()),
                Some(sel!(toggleLogin:)),
                mtm,
            )
        };
        login_box.setFrame(rect(22.0, 56.0, 300.0, 22.0));
        content.addSubview(&login_box);

        let hint = NSTextField::labelWithString(
            &ns("Switch between Schedule, Always On and Off from the menu bar.\nEnd at is used for Always On. Fades out over 20 min."),
            mtm,
        );
        hint.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
        hint.setTextColor(Some(&objc2_app_kit::NSColor::secondaryLabelColor()));
        hint.setFrame(rect(24.0, 14.0, 360.0, 32.0));
        content.addSubview(&hint);

        window.center();
        Settings {
            window,
            on_picker,
            off_picker,
            start_slider,
            start_label,
            end_slider,
            end_label,
            warmup_slider,
            warmup_label,
            login_box,
        }
    }
}

/// CoreGraphics display reconfiguration callback (runs on the main run loop).
unsafe extern "C" fn display_changed(_display: u32, flags: u32, user_info: *mut c_void) {
    if flags & gamma::BEGIN_CONFIGURATION_FLAG != 0 {
        return;
    }
    // SAFETY: user_info is the app delegate, which lives for the whole process.
    let delegate = unsafe { &*(user_info as *const Delegate) };
    // Coalesce the burst of callbacks and let the new configuration settle.
    delegate.cancel_perform(sel!(displaysChanged:));
    delegate.perform_after(sel!(displaysChanged:), 0.5);
}

/// If another copy is already running, ask it to show Settings and exit.
fn hand_off_to_running_instance() -> bool {
    let Some(bundle_id) = NSBundle::mainBundle().bundleIdentifier() else { return false };
    if NSRunningApplication::runningApplicationsWithBundleIdentifier(&bundle_id).count() <= 1 {
        return false;
    }
    unsafe {
        NSDistributedNotificationCenter::defaultCenter().postNotificationName_object_userInfo_deliverImmediately(
            &ns(OPEN_SETTINGS_NOTIFICATION),
            None,
            None,
            true,
        );
    }
    true
}

/// The app used to be called BlueLight. Bring its settings and login item
/// over, and quit it if it's still running: two filters would stack.
fn migrate_from_bluelight() {
    config::migrate_legacy();
    login::migrate_legacy();
    for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&ns(LEGACY_BUNDLE_ID)).iter() {
        app.terminate();
    }
}

fn main() {
    let mtm = MainThreadMarker::new().expect("must run on the main thread");
    if hand_off_to_running_instance() {
        return;
    }
    migrate_from_bluelight();
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory); // no Dock icon
    let delegate = Delegate::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    app.run();
}
